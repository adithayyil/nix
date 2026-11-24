mod library;
mod playback;
mod stremio;

use crate::{
    addons::Addons,
    config::{Config, StreamRules, User, fingerprint, new_key},
    media::Item,
    net::{Net, Upstream},
    store::Store,
    torbox::TorBox,
};
use anyhow::Result;
use argon2::{Argon2, PasswordHash, PasswordVerifier};
use axum::{
    Json, Router,
    extract::{ConnectInfo, DefaultBodyLimit, FromRequestParts, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header, request::Parts},
    middleware,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use moka::future::Cache;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    net::{IpAddr, SocketAddr},
    ops::Deref,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::sync::Semaphore;
use url::Url;
use uuid::Uuid;
use zeroize::Zeroizing;

#[derive(Clone)]
pub struct App(Arc<Shared>);

pub struct Shared {
    addons: Addons,
    net: Net,
    torbox: Option<TorBox>,
    torbox_search: bool,
    store: Store,
    users: HashMap<String, User>,
    passwords: Arc<Semaphore>,
    auth_limits: Cache<IpAddr, Arc<AtomicU32>>,
    trust_cloudflare: bool,
    quick: Mutex<HashMap<String, Quick>>,
    rules: StreamRules,
    public_url: Url,
    stremio_key: Option<[u8; 32]>,
    playback: playback::State,
}

impl Deref for App {
    type Target = Shared;
    fn deref(&self) -> &Shared {
        &self.0
    }
}

impl App {
    pub fn new(cfg: Config) -> Result<Self> {
        let net = Net::new(Duration::from_secs(cfg.upstream_timeout_seconds))?;
        let torbox = cfg
            .torbox_key
            .clone()
            .map(|key| TorBox::new(net.clone(), key));
        Self::with_torbox(cfg, net, torbox)
    }
    pub(crate) fn with_torbox(cfg: Config, net: Net, torbox: Option<TorBox>) -> Result<Self> {
        let store = Store::open(&cfg.database)?;
        Ok(Self(Arc::new(Shared {
            users: cfg
                .users
                .into_iter()
                .map(|user| (user.id(), user))
                .collect(),
            passwords: Arc::new(Semaphore::new(3)),
            auth_limits: Cache::builder()
                .max_capacity(4096)
                .time_to_live(Duration::from_secs(60))
                .build(),
            trust_cloudflare: cfg.trust_cloudflare,
            quick: Mutex::new(HashMap::new()),
            store,
            rules: cfg.streams,
            net: net.clone(),
            addons: Addons::new(cfg.addons, net),
            torbox,
            torbox_search: cfg.torbox_search,
            public_url: cfg.public_url,
            stremio_key: cfg.stremio_key,
            playback: playback::State::new(cfg.max_relay_streams),
        })))
    }

    fn safe_payload(&self, text: &str) -> bool {
        !self
            .torbox
            .as_ref()
            .is_some_and(|tb| tb.contains_secret(text))
    }
}

pub fn router(app: App) -> Router {
    let jellyfin = Router::new()
        .route("/System/Info/Public", get(public_info))
        .route("/Users/Public", get(|| async { Json(json!([])) }))
        .route("/Users/AuthenticateByName", post(login))
        .route("/Users/AuthenticateWithQuickConnect", post(quick_login))
        .route("/Users/Me", get(me))
        .route("/QuickConnect/Enabled", get(|| async { Json(true) }))
        .route("/QuickConnect/Initiate", post(quick_start).get(quick_start))
        .route("/QuickConnect/Connect", get(quick_poll))
        .route("/QuickConnect/Authorize", post(quick_approve))
        .route("/Sessions/Logout", post(logout))
        .route("/Sessions", get(|_: Auth| async { Json(json!([])) }))
        .merge(library::routes())
        .merge(playback::routes());
    Router::new()
        .route("/healthz", get(|| async { Json(json!({"status":"ok"})) }))
        .route(
            "/",
            get(|| async { Json(json!({"name":"watch","version":env!("CARGO_PKG_VERSION")})) }),
        )
        .nest("/jellyfin", jellyfin)
        .merge(stremio::routes())
        .layer(DefaultBodyLimit::max(64 * 1024))
        .layer(middleware::map_response(no_shared_cache))
        .with_state(app)
}

async fn no_shared_cache(mut response: Response) -> Response {
    response
        .headers_mut()
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("private, no-store"));
    response
}

#[derive(Debug, Clone, Copy)]
struct Error(StatusCode, &'static str);
type Reply<T> = std::result::Result<T, Error>;

impl Error {
    const UNAUTHORIZED: Self = Self(
        StatusCode::UNAUTHORIZED,
        "sign-in required or credentials rejected",
    );
    const FORBIDDEN: Self = Self(StatusCode::FORBIDDEN, "access denied");
    const MISSING: Self = Self(StatusCode::NOT_FOUND, "not found");
    const BUSY: Self = Self(
        StatusCode::TOO_MANY_REQUESTS,
        "too many requests; try again shortly",
    );
    const UPSTREAM: Self = Self(StatusCode::BAD_GATEWAY, "upstream source unavailable");
    const INVALID: Self = Self(StatusCode::BAD_REQUEST, "invalid request");
    const INTERNAL: Self = Self(
        StatusCode::INTERNAL_SERVER_ERROR,
        "server storage unavailable",
    );
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        (
            self.0,
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({"Message":self.1})),
        )
            .into_response()
    }
}

impl From<anyhow::Error> for Error {
    fn from(_: anyhow::Error) -> Self {
        tracing::warn!("database operation failed");
        Self::INTERNAL
    }
}

impl From<Upstream> for Error {
    fn from(err: Upstream) -> Self {
        match err {
            Upstream::Timeout => Self(StatusCode::GATEWAY_TIMEOUT, "upstream timed out"),
            Upstream::Rejected(StatusCode::NOT_FOUND) => Self::MISSING,
            Upstream::Rejected(StatusCode::TOO_MANY_REQUESTS) => Self(
                StatusCode::SERVICE_UNAVAILABLE,
                "upstream rate limit reached",
            ),
            _ => Self::UPSTREAM,
        }
    }
}

#[derive(Default)]
struct Params(HashMap<String, String>);
impl Params {
    fn parse(pairs: HashMap<String, String>) -> Self {
        Self(
            pairs
                .into_iter()
                .map(|(k, v)| (k.to_ascii_lowercase(), v))
                .collect(),
        )
    }
    fn raw(query: Option<&str>) -> Self {
        Self::parse(
            url::form_urlencoded::parse(query.unwrap_or_default().as_bytes())
                .into_owned()
                .collect(),
        )
    }
    fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }
    fn has(&self, key: &str, value: &str) -> bool {
        self.get(key)
            .is_some_and(|raw| raw.split(',').any(|p| p.eq_ignore_ascii_case(value)))
    }
    fn count(&self, key: &str, default: usize, max: usize) -> usize {
        self.get(key)
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
            .min(max)
    }
    fn list(&self, key: &str, max: usize) -> Vec<String> {
        self.get(key)
            .unwrap_or_default()
            .split(',')
            .filter(|s| !s.is_empty())
            .take(max)
            .map(str::to_owned)
            .collect()
    }
}

type Q = Query<HashMap<String, String>>;

fn page(items: Vec<Item>, total: usize) -> Json<Value> {
    Json(json!({"Items":items, "TotalRecordCount":total}))
}

struct Auth {
    id: String,
    user: User,
    token_hash: String,
}

impl FromRequestParts<App> for Auth {
    type Rejection = Error;
    async fn from_request_parts(parts: &mut Parts, app: &App) -> Reply<Self> {
        let q = Params::raw(parts.uri.query());
        let headers = &parts.headers;
        let authorization = headers
            .get(header::AUTHORIZATION)
            .or_else(|| headers.get("x-emby-authorization"))
            .and_then(|v| v.to_str().ok());
        let token = headers
            .get("x-emby-token")
            .or_else(|| headers.get("x-mediabrowser-token"))
            .and_then(|v| v.to_str().ok())
            .or_else(|| authorization.and_then(auth_token))
            .or_else(|| q.get("apikey"))
            .ok_or(Error::UNAUTHORIZED)?;
        if !valid_key(token) {
            return Err(Error::UNAUTHORIZED);
        }
        let token_hash = fingerprint(token.as_bytes());
        let (id, revision) = app
            .store
            .session(token_hash.clone())
            .await?
            .ok_or(Error::UNAUTHORIZED)?;
        let user = app
            .users
            .get(&id)
            .filter(|u| u.revision() == revision)
            .cloned()
            .ok_or(Error::UNAUTHORIZED)?;
        if q.get("userid").is_some_and(|requested| requested != id) {
            return Err(Error::FORBIDDEN);
        }
        Ok(Self {
            id,
            user,
            token_hash,
        })
    }
}

fn auth_token(value: &str) -> Option<&str> {
    let (scheme, data) = value.split_once(' ')?;
    if scheme.eq_ignore_ascii_case("bearer") {
        return Some(data.trim());
    }
    if !scheme.eq_ignore_ascii_case("MediaBrowser") && !scheme.eq_ignore_ascii_case("Emby") {
        return None;
    }
    data.split(',')
        .filter_map(|part| part.trim().split_once('='))
        .find(|(k, _)| k.eq_ignore_ascii_case("Token"))
        .and_then(|(_, v)| v.trim().strip_prefix('"')?.strip_suffix('"'))
}

fn valid_key(token: &str) -> bool {
    token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit())
}

async fn public_info(State(app): State<App>) -> Json<Value> {
    Json(
        json!({"Id":app.store.id,"ServerName":"watch","ProductName":"watch-server","Version":"10.11.0","StartupWizardCompleted":true,"OperatingSystem":std::env::consts::OS,
        "watch": {"version": env!("CARGO_PKG_VERSION"), "webApp": false, "features": {"refreshVersions":1}}}),
    )
}

fn user_json(user: &User) -> Value {
    json!({"Id":user.id(),"Name":user.name,"Policy":{"EnableContentDownloading":user.allow_downloads,"EnableUserPreferenceAccess":true,"EnableLiveTvAccess":false}})
}

async fn issue(app: &App, user: &User) -> Reply<Response> {
    let token = new_key();
    app.store
        .add_session(fingerprint(token.as_bytes()), user.id(), user.revision())
        .await?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({"AccessToken":token,"User":user_json(user),"ServerId":app.store.id})),
    )
        .into_response())
}

fn client_ip(peer: SocketAddr, headers: &HeaderMap, trust_cloudflare: bool) -> IpAddr {
    let ip = peer.ip().to_canonical();
    if trust_cloudflare && ip.is_loopback() {
        let mut forwarded = headers.get_all("cf-connecting-ip").iter();
        if let (Some(addr), None) = (forwarded.next(), forwarded.next())
            && let Some(client) = addr.to_str().ok().and_then(|s| s.parse::<IpAddr>().ok())
        {
            return client.to_canonical();
        }
    }
    ip
}

async fn auth_rate(app: &App, peer: SocketAddr, headers: &HeaderMap) -> Reply<()> {
    let ip = client_ip(peer, headers, app.trust_cloudflare);
    let counter = app
        .auth_limits
        .get_with(ip, async { Arc::new(AtomicU32::new(0)) })
        .await;
    counter
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
            (n < 16).then_some(n + 1)
        })
        .map(|_| ())
        .map_err(|_| Error::BUSY)
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Login {
    #[serde(alias = "username")]
    username: String,
    #[serde(default, alias = "Password", alias = "pw")]
    pw: String,
}

async fn login(
    State(app): State<App>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(login): Json<Login>,
) -> Reply<Response> {
    auth_rate(&app, peer, &headers).await?;
    if login.pw.is_empty() || login.pw.len() > 256 || login.username.len() > 64 {
        return Err(Error::UNAUTHORIZED);
    }
    let user = app.users.get(&fingerprint(
        login.username.trim().to_ascii_lowercase().as_bytes(),
    ));
    let hash = user
        .or_else(|| app.users.values().next())
        .ok_or(Error::INTERNAL)?
        .password_hash
        .clone();
    let password = Zeroizing::new(login.pw);
    let permit = app
        .passwords
        .clone()
        .try_acquire_owned()
        .map_err(|_| Error::BUSY)?;
    let valid = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        PasswordHash::new(&hash).is_ok_and(|hash| {
            Argon2::default()
                .verify_password(password.as_bytes(), &hash)
                .is_ok()
        })
    })
    .await
    .map_err(|_| Error::INTERNAL)?;
    if !valid {
        return Err(Error::UNAUTHORIZED);
    }
    issue(&app, user.ok_or(Error::UNAUTHORIZED)?).await
}

async fn me(auth: Auth) -> Json<Value> {
    Json(user_json(&auth.user))
}
async fn logout(State(app): State<App>, auth: Auth) -> Reply<StatusCode> {
    app.store.logout(auth.token_hash).await?;
    Ok(StatusCode::NO_CONTENT)
}

struct Quick {
    code: String,
    expires: Instant,
    user: Option<(String, String)>,
}

async fn quick_start(
    State(app): State<App>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Reply<Json<Value>> {
    auth_rate(&app, peer, &headers).await?;
    let mut requests = app.quick.lock().map_err(|_| Error::INTERNAL)?;
    let now = Instant::now();
    requests.retain(|_, req| req.expires > now);
    if requests.len() >= 128 {
        return Err(Error::BUSY);
    }
    let used: HashSet<_> = requests.values().map(|r| r.code.as_str()).collect();
    let code = (0..16)
        .map(|_| format!("{:06}", (Uuid::new_v4().as_u128() as u64) % 1_000_000))
        .find(|c| !used.contains(c.as_str()))
        .ok_or(Error::BUSY)?;
    let secret = new_key();
    requests.insert(
        fingerprint(secret.as_bytes()),
        Quick {
            code: code.clone(),
            expires: now + Duration::from_secs(300),
            user: None,
        },
    );
    Ok(Json(
        json!({"Secret":secret,"Code":code,"Authenticated":false}),
    ))
}

async fn quick_poll(State(app): State<App>, Query(raw): Q) -> Reply<Json<Value>> {
    let q = Params::parse(raw);
    let secret = q
        .get("secret")
        .filter(|s| valid_key(s))
        .ok_or(Error::MISSING)?;
    let requests = app.quick.lock().map_err(|_| Error::INTERNAL)?;
    let req = requests
        .get(&fingerprint(secret.as_bytes()))
        .filter(|r| r.expires > Instant::now())
        .ok_or(Error::MISSING)?;
    Ok(Json(
        json!({"Secret":secret,"Code":req.code,"Authenticated":req.user.is_some()}),
    ))
}

async fn quick_approve(
    State(app): State<App>,
    auth: Auth,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(raw): Q,
) -> Reply<Json<bool>> {
    auth_rate(&app, peer, &headers).await?;
    let q = Params::parse(raw);
    let code = q.get("code").ok_or(Error::INVALID)?;
    let mut requests = app.quick.lock().map_err(|_| Error::INTERNAL)?;
    let Some(req) = requests
        .values_mut()
        .find(|r| r.code == code && r.expires > Instant::now() && r.user.is_none())
    else {
        return Ok(Json(false));
    };
    req.user = Some((auth.id, auth.user.revision()));
    Ok(Json(true))
}

#[derive(Deserialize)]
struct QuickSecret {
    #[serde(rename = "Secret")]
    secret: String,
}

async fn quick_login(State(app): State<App>, Json(body): Json<QuickSecret>) -> Reply<Response> {
    if !valid_key(&body.secret) {
        return Err(Error::UNAUTHORIZED);
    }
    let user = {
        let mut requests = app.quick.lock().map_err(|_| Error::INTERNAL)?;
        let key = fingerprint(body.secret.as_bytes());
        if !requests
            .get(&key)
            .is_some_and(|r| r.expires > Instant::now() && r.user.is_some())
        {
            return Err(Error::UNAUTHORIZED);
        }
        let (id, revision) = requests
            .remove(&key)
            .and_then(|r| r.user)
            .ok_or(Error::UNAUTHORIZED)?;
        app.users
            .get(&id)
            .filter(|u| u.revision() == revision)
            .ok_or(Error::UNAUTHORIZED)?
    };
    issue(&app, user).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_trusts_a_single_forwarded_address_from_a_configured_loopback_proxy() {
        let local: SocketAddr = "127.0.0.1:9000".parse().unwrap();
        let remote: SocketAddr = "192.0.2.1:9000".parse().unwrap();
        let mut headers = HeaderMap::new();
        headers.insert("cf-connecting-ip", HeaderValue::from_static("2001:db8::5"));
        assert_eq!(client_ip(local, &headers, false), local.ip());
        assert_eq!(client_ip(remote, &headers, true), remote.ip());
        assert_eq!(client_ip(local, &headers, true).to_string(), "2001:db8::5");
        headers.append("cf-connecting-ip", HeaderValue::from_static("192.0.2.3"));
        assert_eq!(client_ip(local, &headers, true), local.ip());
    }
}

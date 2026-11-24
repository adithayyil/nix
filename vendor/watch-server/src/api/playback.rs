use super::{App, Auth, Error, Params, Q, Reply, library};
use crate::{
    addons::{Offer, Track},
    config::fingerprint,
    media::{Id, visible},
    net::{UpResult, Upstream, allow_range},
    torbox::{self, Torrent},
};
use axum::{
    Json, Router,
    body::Body,
    extract::{Path, State as AppState},
    http::{HeaderMap, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use futures_util::StreamExt;
use moka::future::Cache;
use regex::Regex;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    sync::{Arc, LazyLock},
    time::Duration,
};
use tokio::sync::Semaphore;
use url::Url;
use uuid::Uuid;

pub const MAX_TICKS: u64 = 100 * 60 * 60 * 10_000_000;

pub(super) struct State {
    lists: Cache<(String, String), Arc<Vec<Candidate>>>,
    versions: Cache<(String, String), Arc<Candidate>>,
    public: Cache<String, Arc<Candidate>>,
    subtitles: Cache<String, (String, Track)>,
    permits: Arc<Semaphore>,
}

impl State {
    pub fn new(relays: usize) -> Self {
        Self {
            lists: Cache::builder()
                .max_capacity(180)
                .time_to_live(Duration::from_secs(75))
                .build(),
            versions: Cache::builder()
                .max_capacity(3200)
                .time_to_live(Duration::from_secs(8 * 3600))
                .build(),
            public: Cache::builder()
                .max_capacity(2500)
                .time_to_live(Duration::from_secs(8 * 3600))
                .build(),
            subtitles: Cache::builder()
                .max_capacity(1800)
                .time_to_live(Duration::from_secs(2 * 3600))
                .build(),
            permits: Arc::new(Semaphore::new(relays)),
        }
    }
}

#[derive(Clone)]
pub enum Input {
    Direct(Url, BTreeMap<String, String>),
    Torrent(Torrent),
}

#[derive(Clone)]
pub struct Candidate {
    pub id: String,
    pub label: String,
    pub details: String,
    pub source: String,
    pub filename: Option<String>,
    pub size: Option<u64>,
    pub resolution: Option<u32>,
    pub encode: Option<&'static str>,
    pub binge_group: Option<String>,
    pub container: Option<String>,
    pub subtitles: Vec<Track>,
    pub input: Input,
}

pub(super) fn routes() -> Router<App> {
    Router::new()
        .route(
            "/Items/{id}/PlaybackInfo",
            post(playback_info).get(playback_get),
        )
        .route("/Videos/{id}/{file}", get(video))
        .route("/Subtitles/{ticket}", get(subtitle))
        .route("/Sessions/Playing", post(playing))
        .route("/Sessions/Playing/Progress", post(progress))
        .route("/Sessions/Playing/Stopped", post(stopped))
}

pub(super) async fn candidates(
    app: &App,
    kind: &str,
    id: &str,
    refresh: bool,
) -> Reply<Arc<Vec<Candidate>>> {
    let key = (kind.to_owned(), id.to_owned());
    if refresh {
        app.playback.lists.invalidate(&key).await;
    }
    app.playback
        .lists
        .try_get_with(key, async {
            let torbox = async {
                if let Some(tb) = app.torbox.as_ref().filter(|_| app.torbox_search) {
                    tb.offers(kind, id).await
                } else {
                    Ok(Vec::new())
                }
            };
            let ((mut offers, addons_failed), native) =
                tokio::join!(app.addons.offers(kind, id, refresh), torbox);
            let mut backend_failed = false;
            match native {
                Ok(native) => offers.extend(native),
                Err(error) => {
                    backend_failed = true;
                    tracing::debug!(?error, "TorBox search unavailable");
                }
            }
            let mut accepted: Vec<Candidate> = offers
                .into_iter()
                .filter_map(|offer| normalize(app, kind, id, offer))
                .collect();
            order(app, &mut accepted);
            let mut torrents = HashSet::new();
            let hashes: Vec<_> = accepted
                .iter()
                .filter_map(|v| match &v.input {
                    Input::Torrent(t) if torrents.insert(t.hash.clone()) => Some(t.hash.clone()),
                    _ => None,
                })
                .take(195)
                .collect();
            if let Some(tb) = &app.torbox
                && !hashes.is_empty()
            {
                let available = tb.cached(&hashes).await;
                if let Err(error) = available {
                    backend_failed = true;
                    tracing::debug!(?error, "TorBox cache check unavailable");
                }
                accepted.retain(|v| match &v.input {
                    Input::Torrent(t) => available
                        .as_ref()
                        .is_ok_and(|available| available.contains(&t.hash)),
                    _ => true,
                });
            }
            let mut seen = HashSet::new();
            accepted.retain(|v| seen.insert(v.id.clone()));
            accepted.truncate(96);
            if accepted.is_empty() && (addons_failed || backend_failed) {
                return Err(Error::UPSTREAM);
            }
            Ok(Arc::new(accepted))
        })
        .await
        .map_err(|e| *e)
}

static RES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[^a-z0-9])(2160|1080|720|576|480)[pi](?:$|[^a-z0-9])|\b(?:4k|uhd)\b")
        .unwrap()
});
static HEVC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(?:x265|h[. _-]?265|hevc)\b").unwrap());
static AVC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(?:x264|h[. _-]?264|avc)\b").unwrap());

fn normalize(app: &App, kind: &str, id: &str, offer: Offer) -> Option<Candidate> {
    let raw = &offer.raw;
    let name = visible(raw.name.as_deref().unwrap_or(""), 100);
    let details = visible(
        raw.description
            .as_deref()
            .or(raw.title.as_deref())
            .unwrap_or(""),
        700,
    );
    let filename = raw
        .behavior_hints
        .as_ref()
        .and_then(|h| h.filename())
        .map(|s| visible(s, 220));
    let binge_group = raw
        .behavior_hints
        .as_ref()
        .and_then(|h| h.binge_group.as_ref())
        .map(|s| visible(s, 160));
    let label = if name.is_empty() {
        filename.clone().unwrap_or_else(|| offer.source.clone())
    } else {
        name
    };
    let size = raw
        .behavior_hints
        .as_ref()
        .and_then(|h| h.video_size.as_ref())
        .and_then(|size| size.as_u64().or_else(|| size.as_str()?.parse().ok()));
    let search = format!(
        "{} {} {} {}",
        offer.source,
        label,
        details,
        filename.as_deref().unwrap_or("")
    );
    if !app.safe_payload(&search) || binge_group.as_deref().is_some_and(|s| !app.safe_payload(s)) {
        return None;
    }
    let lower = search.to_lowercase();
    if app.rules.exclude.iter().any(|s| lower.contains(s)) {
        return None;
    }
    let resolution = RES
        .captures(&search)
        .and_then(|c| c.get(1).map_or(Some(2160), |v| v.as_str().parse().ok()));
    if resolution
        .zip(app.rules.max_resolution)
        .is_some_and(|(value, max)| value > max)
        || size
            .zip(app.rules.max_size_mib)
            .is_some_and(|(value, max)| value > max.saturating_mul(1 << 20))
    {
        return None;
    }
    let encode = if HEVC.is_match(&search) {
        Some("HEVC")
    } else if AVC.is_match(&search) {
        Some("AVC")
    } else if lower.contains("av1") {
        Some("AV1")
    } else {
        None
    };
    let headers = raw
        .behavior_hints
        .as_ref()
        .and_then(|h| h.proxy_headers.as_ref())
        .map(|h| &h.request);
    let headers = headers
        .into_iter()
        .flatten()
        .map(|(name, value)| {
            let name = name.to_ascii_lowercase();
            if !matches!(name.as_str(), "user-agent" | "referer" | "origin")
                || value.len() > 2048
                || !app.safe_payload(value)
                || axum::http::HeaderValue::from_str(value).is_err()
            {
                return None;
            }
            Some((name, value.clone()))
        })
        .collect::<Option<BTreeMap<_, _>>>();
    let direct = raw
        .url
        .as_deref()
        .and_then(|raw| offer.http(raw))
        .filter(|url| {
            app.safe_payload(url.as_str())
                && url.host_str().is_none_or(|host| {
                    !matches!(host, "torbox.app" | "tb-cdn.io")
                        && !host.ends_with(".torbox.app")
                        && !host.ends_with(".tb-cdn.io")
                })
        });
    let (input, identity, path) = match (direct, headers) {
        (Some(url), Some(headers)) => {
            let identity = format!("http:{url}|{}", serde_json::to_string(&headers).ok()?);
            let path = url.path().to_string();
            (Input::Direct(url, headers), identity, path)
        }
        _ if app.torbox.is_some() => {
            let hash = raw
                .info_hash
                .as_deref()
                .and_then(torbox::hash)
                .or_else(|| torbox::magnet(raw.url.as_deref()?))?;
            let identity = format!(
                "torrent:{hash}:{}",
                raw.file_idx.map_or_else(
                    || filename.as_deref().unwrap_or_default().to_ascii_lowercase(),
                    |i| i.to_string()
                )
            );
            let path = filename.clone().unwrap_or_default();
            (
                Input::Torrent(Torrent {
                    hash,
                    file_idx: raw.file_idx,
                    filename: filename.clone(),
                    episode: torbox::episode(id).map(|(_, ep)| ep),
                    is_series: kind == "series",
                }),
                identity,
                path,
            )
        }
        _ => return None,
    };
    let container = filename
        .as_deref()
        .and_then(container)
        .or_else(|| container(&path));
    let subtitles = raw
        .subtitles
        .clone()
        .unwrap_or_default()
        .into_iter()
        .take(12)
        .filter_map(|s| offer.track(s))
        .filter(|track| app.safe_payload(track.url.as_str()) && app.safe_payload(&track.lang))
        .collect();
    Some(Candidate {
        id: fingerprint(identity.as_bytes())[..32].to_owned(),
        label,
        details,
        source: offer.source,
        filename,
        size,
        resolution,
        encode,
        binge_group,
        container,
        subtitles,
        input,
    })
}

fn container(s: &str) -> Option<String> {
    let ext = s.rsplit_once('.')?.1.to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "mkv" | "mp4" | "m4v" | "webm" | "avi" | "mov" | "mpeg" | "mpg" | "ts" | "m2ts" | "m3u8"
    )
    .then_some(ext)
}

fn order(app: &App, candidates: &mut [Candidate]) {
    candidates.sort_by_cached_key(|v| {
        let distance = v
            .resolution
            .map_or(u32::MAX, |v| v.abs_diff(app.rules.prefer_resolution));
        let hay = format!(
            "{} {} {} {}",
            v.label,
            v.details,
            v.encode.unwrap_or_default(),
            v.filename.as_deref().unwrap_or_default()
        )
        .to_lowercase();
        let preferences: Vec<_> = app.rules.prefer.iter().map(|p| !hay.contains(p)).collect();
        (distance, preferences, matches!(v.input, Input::Torrent(_)))
    });
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct Playback {
    user_id: Option<String>,
    media_source_id: Option<String>,
    skip_subtitles: bool,
    all_versions: bool,
    refresh: bool,
}

async fn playback_info(
    AppState(app): AppState<App>,
    auth: Auth,
    Path(id): Path<String>,
    body: Option<Json<Playback>>,
) -> Reply<Json<Value>> {
    browse_versions(&app, &auth, id, body.map(|Json(p)| p).unwrap_or_default()).await
}

async fn playback_get(
    AppState(app): AppState<App>,
    auth: Auth,
    Path(id): Path<String>,
    axum::extract::Query(raw): Q,
) -> Reply<Json<Value>> {
    let q = Params::parse(raw);
    browse_versions(
        &app,
        &auth,
        id,
        Playback {
            media_source_id: q.get("mediasourceid").map(str::to_owned),
            skip_subtitles: q.has("skipsubtitles", "true"),
            all_versions: q.has("allversions", "true"),
            refresh: q.has("refresh", "true"),
            ..Playback::default()
        },
    )
    .await
}

async fn browse_versions(app: &App, auth: &Auth, key: String, p: Playback) -> Reply<Json<Value>> {
    if p.user_id.is_some_and(|user| user != auth.id) {
        return Err(Error::FORBIDDEN);
    }
    let id = Id::parse(&key)
        .filter(|id| id.playable() && id.key() == key)
        .ok_or(Error::MISSING)?;
    let (kind, raw_id) = id.stream_resource();
    let list = if let Some(selected) = &p.media_source_id {
        if let Some(stored) = app
            .playback
            .versions
            .get(&(key.clone(), selected.clone()))
            .await
        {
            Arc::new(vec![stored.as_ref().clone()])
        } else {
            candidates(app, kind, raw_id, p.refresh).await?
        }
    } else {
        candidates(app, kind, raw_id, p.refresh).await?
    };
    let mut views = Vec::new();
    let n = if p.all_versions { 96 } else { app.rules.limit };
    let mut options = list
        .iter()
        .filter(|v| p.media_source_id.as_ref().is_none_or(|id| *id == v.id))
        .take(n);
    let external =
        if !p.skip_subtitles && p.media_source_id.is_some() && options.clone().next().is_some() {
            app.addons.subtitles(kind, raw_id).await
        } else {
            Vec::new()
        };
    for v in &mut options {
        let (path, headers) = match &v.input {
            Input::Direct(url, headers) => (Some(url), headers.clone()),
            Input::Torrent(_) => (None, BTreeMap::new()),
        };
        app.playback
            .versions
            .insert((key.clone(), v.id.clone()), Arc::new(v.clone()))
            .await;
        let mut tracks = Vec::new();
        if !p.skip_subtitles && p.media_source_id.is_some() {
            let mut seen = HashSet::new();
            for track in v
                .subtitles
                .iter()
                .chain(&external)
                .filter(|track| {
                    app.safe_payload(track.url.as_str())
                        && app.safe_payload(&track.lang)
                        && seen.insert(track.url.as_str())
                })
                .take(12)
            {
                let ticket = Uuid::new_v4().simple().to_string();
                app.playback
                    .subtitles
                    .insert(ticket.clone(), (auth.id.clone(), track.clone()))
                    .await;
                let codec = if track.url.path().ends_with(".vtt") {
                    "vtt"
                } else if track.url.path().ends_with(".ass") {
                    "ass"
                } else {
                    "subrip"
                };
                tracks.push(json!({"Index":tracks.len(),"Type":"Subtitle","Codec":codec,"Language":track.lang,"DisplayTitle":track.lang,"IsExternal":true,"DeliveryUrl":format!("/jellyfin/Subtitles/{ticket}")}));
            }
        }
        let name = if v.details.is_empty() || v.details == v.label {
            v.label.clone()
        } else {
            format!("{} · {}", v.label, v.details.replace('\n', " · "))
        };
        views.push(json!({ "Id":v.id, "Name":name, "Type":"Default", "Protocol":"Http", "SupportsDirectPlay":true, "SupportsDirectStream":true,
            "SupportsTranscoding":false, "IsRemote":true, "Path":path.map(Url::as_str), "Container":v.container, "Size":v.size, "RequiredHttpHeaders":headers,
            "MediaStreams":tracks, "watch":{"addon": v.source,"filename":v.filename,"resolution":v.resolution.map(|r| format!("{r}p")),"encode":v.encode,
                "cached": if matches!(v.input, Input::Torrent(_)) { Some(true) } else { None }, "bingeGroup":v.binge_group} }));
    }
    Ok(Json(
        json!({"MediaSources":views,"PlaySessionId":Uuid::new_v4().simple().to_string()}),
    ))
}

async fn video(
    AppState(app): AppState<App>,
    _: Auth,
    Path((item, file)): Path<(String, String)>,
    axum::extract::Query(raw): Q,
    method: Method,
    headers: HeaderMap,
) -> Reply<Response> {
    if file != "stream" && !file.starts_with("stream.") {
        return Err(Error::MISSING);
    }
    let q = Params::parse(raw);
    let source = q
        .get("mediasourceid")
        .filter(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or(Error::INVALID)?;
    let v = app
        .playback
        .versions
        .get(&(item, source.to_owned()))
        .await
        .ok_or(Error::MISSING)?;
    response(&app, &v, method, headers).await
}

pub(super) async fn ticket(app: &App, v: &Candidate) -> Url {
    let ticket = Uuid::new_v4().simple().to_string();
    app.playback
        .public
        .insert(ticket.clone(), Arc::new(v.clone()))
        .await;
    app.public_url.join(&format!("/p/{ticket}")).unwrap()
}

pub(super) async fn public_video(
    AppState(app): AppState<App>,
    Path(ticket): Path<String>,
    method: Method,
    headers: HeaderMap,
) -> Reply<Response> {
    let v = app
        .playback
        .public
        .get(&ticket)
        .await
        .ok_or(Error::MISSING)?;
    response(&app, &v, method, headers).await
}

async fn response(app: &App, v: &Candidate, method: Method, headers: HeaderMap) -> Reply<Response> {
    match &v.input {
        Input::Direct(url, required) if required.is_empty() => Ok((
            StatusCode::TEMPORARY_REDIRECT,
            [
                (header::LOCATION, url.as_str()),
                (header::CACHE_CONTROL, "private, no-store"),
            ],
        )
            .into_response()),
        Input::Direct(_, _) => Err(Error::FORBIDDEN),
        Input::Torrent(torrent) => {
            let tb = app.torbox.as_ref().ok_or(Error::MISSING)?;
            if !allow_range(&headers) {
                return Err(Error(
                    StatusCode::RANGE_NOT_SATISFIABLE,
                    "only a single byte range is supported",
                ));
            }
            let permit = app
                .playback
                .permits
                .clone()
                .try_acquire_owned()
                .map_err(|_| Error::BUSY)?;
            let on_cdn = tokio::time::timeout(
                Duration::from_secs(30),
                tb.fetch(torrent, &method, &headers),
            )
            .await
            .map_err(|_| Upstream::Timeout)??;
            let status = on_cdn.status();
            if !matches!(
                status,
                StatusCode::OK | StatusCode::PARTIAL_CONTENT | StatusCode::RANGE_NOT_SATISFIABLE
            ) {
                return Err(Upstream::Rejected(status).into());
            }
            let upstream = on_cdn.headers();
            let content_type = upstream
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("application/octet-stream");
            let content_type = content_type.split(';').next().unwrap_or_default().trim();
            if status != StatusCode::RANGE_NOT_SATISFIABLE
                && !content_type.starts_with("video/")
                && !content_type.starts_with("audio/")
                && !matches!(
                    content_type,
                    "application/octet-stream" | "binary/octet-stream" | "application/x-matroska"
                )
            {
                return Err(Error::UPSTREAM);
            }
            if status == StatusCode::PARTIAL_CONTENT
                && upstream.get(header::CONTENT_RANGE).is_none()
            {
                return Err(Error::UPSTREAM);
            }
            if upstream
                .get(header::CONTENT_ENCODING)
                .is_some_and(|v| v != "identity")
            {
                return Err(Error::UPSTREAM);
            }
            let mut proxy = Response::builder()
                .status(status)
                .header(header::CACHE_CONTROL, "private, no-store")
                .header("x-content-type-options", "nosniff");
            for key in [
                header::CONTENT_LENGTH,
                header::CONTENT_RANGE,
                header::ACCEPT_RANGES,
                header::ETAG,
                header::LAST_MODIFIED,
            ] {
                if status == StatusCode::RANGE_NOT_SATISFIABLE && key == header::CONTENT_LENGTH {
                    continue;
                }
                if let Some(v) = upstream
                    .get(&key)
                    .filter(|v| v.to_str().is_ok_and(|s| app.safe_payload(s)))
                {
                    proxy = proxy.header(key, v);
                }
            }
            if status != StatusCode::RANGE_NOT_SATISFIABLE {
                proxy = proxy.header(header::CONTENT_TYPE, content_type);
            }
            let body = if method == Method::HEAD || status == StatusCode::RANGE_NOT_SATISFIABLE {
                Body::empty()
            } else {
                Body::from_stream(on_cdn.bytes_stream().map(move |chunk| {
                    let _hold = &permit;
                    chunk.map_err(|_| std::io::Error::other("upstream media stream ended"))
                }))
            };
            proxy.body(body).map_err(|_| Error::UPSTREAM)
        }
    }
}

async fn subtitle(
    AppState(app): AppState<App>,
    auth: Auth,
    Path(ticket): Path<String>,
) -> Reply<Response> {
    let (_, track) = app
        .playback
        .subtitles
        .get(&ticket)
        .await
        .filter(|(user, _)| *user == auth.id)
        .ok_or(Error::MISSING)?;
    let bytes = app
        .net
        .subtitle(track.url, track.local_origin.as_ref())
        .await?;
    let sample = std::str::from_utf8(&bytes)
        .map_err(|_| Upstream::Invalid)?
        .trim_start_matches('\u{feff}')
        .trim_start();
    if !app.safe_payload(sample)
        || !(sample.starts_with("WEBVTT")
            || sample.starts_with("[Script Info]")
            || sample.contains(" --> "))
    {
        return Err(Error::UPSTREAM);
    }
    Ok((
        [
            (header::CONTENT_TYPE, "text/plain; charset=utf-8"),
            (header::CACHE_CONTROL, "private, no-store"),
            (
                header::HeaderName::from_static("x-content-type-options"),
                "nosniff",
            ),
        ],
        bytes,
    )
        .into_response())
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Event {
    item_id: String,
    user_id: Option<String>,
    position_ticks: Option<u64>,
    run_time_ticks: Option<u64>,
}

async fn report(app: &App, auth: Auth, event: Event, stopped: bool) -> Reply<StatusCode> {
    if event.user_id.is_some_and(|id| id != auth.id) {
        return Err(Error::FORBIDDEN);
    }
    let Some(id) =
        Id::parse(&event.item_id).filter(|id| id.playable() && id.key() == event.item_id)
    else {
        return Err(Error::MISSING);
    };
    let Some(position) = event.position_ticks else {
        return Ok(StatusCode::NO_CONTENT);
    };
    if position > MAX_TICKS {
        return Err(Error::INVALID);
    }
    let duration = if stopped && event.run_time_ticks.is_none() {
        library::metadata(app, &id)
            .await
            .and_then(|m| m.item().run_time_ticks)
    } else {
        event.run_time_ticks
    };
    let done = stopped
        && duration.is_some_and(|runtime| {
            (10_000_000..=MAX_TICKS).contains(&runtime) && position >= runtime * 9 / 10
        });
    app.store
        .update_item(auth.id, id.key(), true, move |data| {
            if done {
                library::complete(data);
            } else if !data.played {
                data.playback_position_ticks = position;
                if position > 0 {
                    data.last_played_date = Some(library::now_iso());
                }
            }
        })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn playing(
    AppState(app): AppState<App>,
    auth: Auth,
    Json(e): Json<Event>,
) -> Reply<StatusCode> {
    report(&app, auth, e, false).await
}
async fn progress(
    AppState(app): AppState<App>,
    auth: Auth,
    Json(e): Json<Event>,
) -> Reply<StatusCode> {
    report(&app, auth, e, false).await
}
async fn stopped(
    AppState(app): AppState<App>,
    auth: Auth,
    Json(e): Json<Event>,
) -> Reply<StatusCode> {
    report(&app, auth, e, true).await
}

pub(super) async fn tracks(app: &App, kind: &str, raw_id: &str) -> UpResult<Vec<Track>> {
    let mut seen = HashSet::new();
    Ok(app
        .addons
        .subtitles(kind, raw_id)
        .await
        .into_iter()
        .filter(|t| {
            app.safe_payload(t.url.as_str())
                && app.safe_payload(&t.lang)
                && seen.insert(t.url.clone())
        })
        .collect())
}

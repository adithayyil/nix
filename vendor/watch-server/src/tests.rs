use crate::{
    api::{App, router},
    config::{AddonConfig, Config, User, hash_password},
    media::Id,
    net::Net,
    torbox::TorBox,
};
use axum::{
    Json, Router,
    body::Body,
    extract::State,
    http::{Method, Request, StatusCode, header},
    response::{IntoResponse, Response},
};
use reqwest::{Client, redirect::Policy};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::{net::TcpListener, task::JoinHandle};
use url::Url;
use zeroize::Zeroizing;

const FILM: &str = "tt9912001";
const SERIES: &str = "tt9912002";
const TORRENT: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const UNCACHED: &str = "cccccccccccccccccccccccccccccccccccccccc";
const NATIVE: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const TB_SECRET: &str = "fixture-only-torbox-secret-not-a-key";
const STREMIO_SECRET: &str = "fixture-only-random-addon-key-for-testing";
const PASSWORD: &str = "fixture-password-1234";
const POSITION: u64 = 3_100_000_000;

struct Server {
    base: Url,
    task: JoinHandle<()>,
}
impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn start(listener: TcpListener, routes: Router) -> Server {
    let base = Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
    let task = tokio::spawn(async move {
        axum::serve(
            listener,
            routes.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });
    Server { base, task }
}

struct Fixture {
    base: Url,
    creates: AtomicUsize,
    checks: AtomicUsize,
    searched: AtomicBool,
    filtered_search: AtomicBool,
    bad_redirect: AtomicBool,
}

impl Fixture {
    fn movie(&self) -> Value {
        json!({"id":FILM,"type":"movie","name":"Fixture & Film","runtime":"94 min","releaseInfo":"2025","poster":self.base.join("poster.jpg").unwrap(),"genres":["Drama"]})
    }
    fn series(&self) -> Value {
        json!({"id":SERIES,"type":"series","name":"Fixture Show","videos":[
        {"id":format!("{SERIES}:1:1"),"title":"First","episode":1,"season":1,"released":"2020-05-01T00:00:00Z"},
        {"id":format!("{SERIES}:1:2"),"title":"Second","episode":2,"season":1,"released":"2020-05-08T00:00:00Z"}]})
    }
}

async fn fixture(State(f): State<Arc<Fixture>>, req: Request<Body>) -> Response {
    let path = req.uri().path();
    let status = |s: StatusCode| s.into_response();
    let tb = path.starts_with("/tb/") || path.starts_with("/torrents/");
    if tb
        && req
            .headers()
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            != format!("Bearer {TB_SECRET}")
    {
        return status(StatusCode::UNAUTHORIZED);
    }
    let query = url::form_urlencoded::parse(req.uri().query().unwrap_or_default().as_bytes())
        .into_owned()
        .collect::<std::collections::BTreeMap<_, _>>();
    let data = match path {
        "/addon/manifest.json" => {
            json!({"id":"fixture.addon","version":"1.0.0","name":"Fixture","types":["movie","series"],
            "resources":["catalog","meta","subtitles",{"name":"stream","types":["movie","series"],"idPrefixes":["tt"]}],"catalogs":[
                {"type":"movie","id":"browse","name":"Fixture films","extra":[{"name":"search"},{"name":"skip"},{"name":"genre","options":["Drama"]}]},
                {"type":"series","id":"browse","name":"Fixture series","extra":[{"name":"search"}]}]})
        }
        "/addon/catalog/movie/browse.json" => json!({"metas":[f.movie()]}),
        "/addon/catalog/series/browse.json" => json!({"metas":[f.series()]}),
        path if path.starts_with("/addon/catalog/movie/browse/") => {
            if path.contains("search=Fixture%20%26%20Film") {
                f.filtered_search.store(true, Ordering::Relaxed);
            }
            if path.contains("skip=") {
                json!({"metas":[]})
            } else {
                json!({"metas":[f.movie()]})
            }
        }
        path if path.starts_with("/addon/catalog/series/browse/") => json!({"metas":[]}),
        path if path == format!("/addon/meta/movie/{FILM}.json") => json!({"meta":f.movie()}),
        path if path == format!("/addon/meta/series/{SERIES}.json") => json!({"meta":f.series()}),
        path if path == format!("/addon/stream/movie/{FILM}.json") => {
            let direct = f.base.join("sample.mp4").unwrap();
            json!({"streams":[
                {"name":"1080p WEB-DL AVC","url":direct,"behaviorHints":{"videoSize":4096,"filename":"clip.mp4"}},
                {"name":"duplicate 1080p","url":direct},
                {"name":"2160p REMUX","url":f.base.join("large.mp4").unwrap()},
                {"name":"uncached 1080p","infoHash":UNCACHED},
                {"name":"1080p torrent","infoHash":TORRENT,"fileIdx":1,"behaviorHints":{"filename":"clip.mkv"}},
                {"name":"never disclose credentials","url":f.base.join(&format!("cdn?key={TB_SECRET}")).unwrap()},
                {"name":"not HTTP","url":"file:///etc/passwd"}]})
        }
        path if path == format!("/addon/subtitles/movie/{FILM}.json") => {
            json!({"subtitles":[{"id":"eng","lang":"eng","url":f.base.join("sub.vtt").unwrap()}]})
        }
        "/sub.vtt" => {
            return (
                [(header::CONTENT_TYPE, "text/vtt")],
                "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nfixture\n",
            )
                .into_response();
        }
        path if path == format!("/torrents/imdb_id:{FILM}") => {
            assert_eq!(query.get("check_cache").unwrap(), "true");
            f.searched.store(true, Ordering::Relaxed);
            json!({"success":true,"data":{"torrents":[{"hash":NATIVE,"title":"720p native TorBox search","cached":true,"size":"4096"}]}})
        }
        "/tb/checkcached" => {
            f.checks.fetch_add(1, Ordering::Relaxed);
            let cached: Vec<_> = query
                .get("hash")
                .unwrap()
                .split(',')
                .filter(|&s| s == TORRENT || s == NATIVE)
                .map(|id| json!({"hash":id}))
                .collect();
            json!({"success":true,"data":cached})
        }
        "/tb/createtorrent" => {
            assert_eq!(req.method(), Method::POST);
            let form = axum::body::to_bytes(req.into_body(), 16 * 1024)
                .await
                .unwrap();
            let form = std::str::from_utf8(&form).unwrap();
            assert!(form.contains(&format!("magnet:?xt=urn:btih:{TORRENT}")));
            f.creates.fetch_add(1, Ordering::Relaxed);
            json!({"success":true,"data":{"torrent_id":244}})
        }
        "/tb/mylist" => {
            assert_eq!(query.get("id").unwrap(), "244");
            json!({"success":true,"data":{"id":244,"hash":TORRENT,"download_finished":true,"download_present":true,"files":[{"id":0,"name":"Sample.mkv","size":1222},{"id":1,"short_name":"clip.mkv","size":4096}]}})
        }
        "/tb/requestdl" => {
            assert_eq!(query.get("token").unwrap(), TB_SECRET);
            assert_eq!(query.get("file_id").unwrap(), "1");
            json!({"success":true,"data":f.base.join(&format!("cdn-redirect/{TB_SECRET}")).unwrap()})
        }
        path if path == format!("/cdn-redirect/{TB_SECRET}") => {
            assert!(req.headers().get(header::AUTHORIZATION).is_none());
            let location = if f.bad_redirect.load(Ordering::Relaxed) {
                "http://127.0.0.1:1/forbidden".into()
            } else {
                format!("/cdn/{TB_SECRET}")
            };
            return (
                StatusCode::TEMPORARY_REDIRECT,
                [(header::LOCATION, location)],
            )
                .into_response();
        }
        path if path == format!("/cdn/{TB_SECRET}") => {
            assert!(req.headers().get(header::AUTHORIZATION).is_none());
            assert!(req.headers().get(header::COOKIE).is_none());
            assert_eq!(req.headers()[header::ACCEPT_ENCODING], "identity");
            let range = req
                .headers()
                .get(header::RANGE)
                .and_then(|v| v.to_str().ok());
            let (at, end) = match range {
                Some("bytes=0-15") => (0, 15),
                Some("bytes=2048-2063") => (2048, 2063),
                None => (0, 4095),
                _ => {
                    return (
                        StatusCode::RANGE_NOT_SATISFIABLE,
                        [(header::CONTENT_RANGE, "bytes */4096")],
                    )
                        .into_response();
                }
            };
            let mut resp = Response::builder()
                .status(if range.is_some() {
                    StatusCode::PARTIAL_CONTENT
                } else {
                    StatusCode::OK
                })
                .header(header::CONTENT_TYPE, "video/x-matroska")
                .header(header::CONTENT_LENGTH, end - at + 1)
                .header(header::ACCEPT_RANGES, "bytes")
                .header(header::SET_COOKIE, format!("test={TB_SECRET}"));
            if range.is_some() {
                resp = resp.header(header::CONTENT_RANGE, format!("bytes {at}-{end}/4096"));
            }
            return resp
                .body(if req.method() == Method::HEAD {
                    Body::empty()
                } else {
                    Body::from((at..=end).map(|n| (n % 251) as u8).collect::<Vec<_>>())
                })
                .unwrap();
        }
        _ => return status(StatusCode::NOT_FOUND),
    };
    Json(data).into_response()
}

fn jelly(base: &Url, path: &str) -> Url {
    base.join(&format!("jellyfin/{path}")).unwrap()
}

async fn json_body(r: reqwest::Response) -> Value {
    let status = r.status();
    let body = r.text().await.unwrap();
    assert!(status.is_success(), "http {status}: {body}");
    assert!(!body.contains(TB_SECRET));
    serde_json::from_str(&body).unwrap()
}

async fn login(client: &Client, base: &Url, username: &str) -> (String, String) {
    let r = client
        .post(jelly(base, "Users/AuthenticateByName"))
        .json(&json!({"Username":username,"Pw":PASSWORD}))
        .send()
        .await
        .unwrap();
    let body = json_body(r).await;
    (
        body["AccessToken"].as_str().unwrap().to_owned(),
        body["User"]["Id"].as_str().unwrap().to_owned(),
    )
}

#[tokio::test]
async fn web_api_persists_isolated_watch_state_and_relays_torbox_ranges_without_credentials() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("watch.sqlite3");
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
    let upstream = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let fixture_base = Url::parse(&format!("http://{}/", upstream.local_addr().unwrap())).unwrap();
    let f = Arc::new(Fixture {
        base: fixture_base.clone(),
        creates: 0.into(),
        checks: 0.into(),
        searched: false.into(),
        filtered_search: false.into(),
        bad_redirect: false.into(),
    });
    let _fixture = start(
        upstream,
        Router::new().fallback(fixture).with_state(f.clone()),
    )
    .await;
    let pass = hash_password(PASSWORD).unwrap();
    let config = || {
        let mut cfg = Config {
            database: db.clone(),
            public_url: base.clone(),
            users: ["lee", "jules"]
                .map(|name| User {
                    name: name.into(),
                    password_hash: pass.clone(),
                    allow_downloads: false,
                })
                .to_vec(),
            cinemeta: false,
            stremio_key: Some(Sha256::digest(STREMIO_SECRET.as_bytes()).into()),
            addons: vec![AddonConfig {
                id: "fixture".into(),
                manifest: Some(fixture_base.join("addon/manifest.json").unwrap()),
                manifest_env: None,
                allow_private: true,
            }],
            ..Config::default()
        };
        cfg.streams.max_resolution = Some(1080);
        cfg.validate().unwrap();
        cfg
    };
    let net = Net::new(Duration::from_secs(3)).unwrap();
    let torbox = TorBox::at(
        net.clone(),
        Zeroizing::new(TB_SECRET.into()),
        fixture_base.join("tb/").unwrap(),
        fixture_base.clone(),
        true,
    );
    let app = App::with_torbox(config(), net, Some(torbox)).unwrap();
    let server = start(listener, router(app)).await;
    let client = Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .build()
        .unwrap();
    let get = |path: &str, token: &str| {
        client.get(jelly(&server.base, path)).header(
            header::AUTHORIZATION,
            format!("MediaBrowser Client=\"watch\", Token=\"{token}\""),
        )
    };
    let post = |path: &str, token: &str, data: Value| {
        client
            .post(jelly(&server.base, path))
            .header("X-Emby-Token", token)
            .json(&data)
    };
    assert_eq!(
        client
            .get(jelly(&server.base, "UserViews"))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let (lee, lee_id) = login(&client, &server.base, "lee").await;
    let (jules, jules_id) = login(&client, &server.base, "jules").await;
    assert_ne!(lee_id, jules_id);
    assert_eq!(
        get(&format!("Items?userId={lee_id}"), &jules)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );
    let views = json_body(get("UserViews", &lee).send().await.unwrap()).await;
    let catalog = views["Items"][0]["Id"].as_str().unwrap();
    let films = json_body(
        get("Items", &lee)
            .query(&[("ParentId", catalog)])
            .send()
            .await
            .unwrap(),
    )
    .await;
    let item = films["Items"][0]["Id"].as_str().unwrap();
    assert_eq!(item, Id::Movie(FILM.into()).key());
    let search = json_body(
        get("Items", &lee)
            .query(&[
                ("SearchTerm", "Fixture & Film"),
                ("IncludeItemTypes", "Movie"),
            ])
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(search["Items"][0]["Id"], item);
    assert!(f.filtered_search.load(Ordering::Relaxed));
    let seasons = json_body(
        get(&format!("Shows/s-{SERIES}/Seasons"), &lee)
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(seasons["Items"][0]["ChildCount"], 2);
    let versions = json_body(
        post(
            &format!("Items/{item}/PlaybackInfo"),
            &lee,
            json!({"SkipSubtitles":true}),
        )
        .send()
        .await
        .unwrap(),
    )
    .await;
    assert_eq!(f.creates.load(Ordering::Relaxed), 0);
    assert!(f.searched.load(Ordering::Relaxed));
    let candidates = versions["MediaSources"].as_array().unwrap();
    assert_eq!(candidates.len(), 3);
    assert!(
        candidates[0]["Path"]
            .as_str()
            .unwrap()
            .ends_with("sample.mp4")
    );
    let torrent = candidates
        .iter()
        .find(|s| s["Name"] == "1080p torrent")
        .unwrap();
    let version = torrent["Id"].as_str().unwrap();
    assert!(torrent["Path"].is_null());
    let play = format!("Videos/{item}/stream?MediaSourceId={version}");
    for (range, expected, start) in [
        ("bytes=0-15", "bytes 0-15/4096", 0),
        ("bytes=2048-2063", "bytes 2048-2063/4096", 2048),
    ] {
        let r = get(&play, &lee)
            .header(header::RANGE, range)
            .header(header::COOKIE, "client-cookie=secret")
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(r.headers()[header::CONTENT_RANGE], expected);
        assert!(!r.headers().contains_key(header::SET_COOKIE));
        assert!(!r.headers().contains_key(header::LOCATION));
        assert_eq!(
            r.bytes().await.unwrap().as_ref(),
            (start..start + 16)
                .map(|n| (n % 251) as u8)
                .collect::<Vec<_>>()
        );
    }
    assert_eq!(f.creates.load(Ordering::Relaxed), 1);
    assert!(f.checks.load(Ordering::Relaxed) >= 2);
    let head = client
        .head(jelly(&server.base, &play))
        .header("X-Emby-Token", &lee)
        .send()
        .await
        .unwrap();
    assert_eq!(head.status(), StatusCode::OK);
    assert_eq!(head.headers()[header::CONTENT_LENGTH], "4096");
    let tracks = json_body(
        post(
            &format!("Items/{item}/PlaybackInfo"),
            &lee,
            json!({"MediaSourceId":version}),
        )
        .send()
        .await
        .unwrap(),
    )
    .await;
    let track = tracks["MediaSources"][0]["MediaStreams"][0]["DeliveryUrl"]
        .as_str()
        .unwrap();
    let text = client
        .get(server.base.join(track).unwrap())
        .header("X-Emby-Token", &lee)
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(text.starts_with("WEBVTT"));
    assert_eq!(
        client
            .get(server.base.join(track).unwrap())
            .header("X-Emby-Token", &jules)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );
    f.bad_redirect.store(true, Ordering::Relaxed);
    let denied = get(&play, &lee).send().await.unwrap();
    assert_eq!(denied.status(), StatusCode::BAD_GATEWAY);
    assert!(!denied.text().await.unwrap().contains(TB_SECRET));
    f.bad_redirect.store(false, Ordering::Relaxed);
    let addon = |tail: &str| {
        server
            .base
            .join(&format!("stremio/{STREMIO_SECRET}/{tail}"))
            .unwrap()
    };
    assert_eq!(
        client
            .get(server.base.join("stremio/wrong/manifest.json").unwrap())
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );
    let manifest = json_body(client.get(addon("manifest.json")).send().await.unwrap()).await;
    assert_eq!(manifest["name"], "watch");
    let streams = json_body(
        client
            .get(addon(&format!("stream/movie/{FILM}.json")))
            .send()
            .await
            .unwrap(),
    )
    .await;
    let watch_url = streams["streams"][1]["url"].as_str().unwrap();
    let r = client
        .get(watch_url)
        .header(header::RANGE, "bytes=2048-2063")
        .header(header::ORIGIN, "https://web.stremio.com")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(r.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN], "*");
    let event =
        |position| json!({"ItemId":item,"PositionTicks":position,"RunTimeTicks":56_400_000_000u64});
    assert_eq!(
        post("Sessions/Playing/Progress", &lee, event(POSITION))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NO_CONTENT
    );
    let resume = json_body(get("UserItems/Resume", &lee).send().await.unwrap()).await;
    assert_eq!(
        resume["Items"][0]["UserData"]["PlaybackPositionTicks"],
        POSITION
    );
    assert_eq!(
        json_body(get("UserItems/Resume", &jules).send().await.unwrap()).await["Items"],
        json!([])
    );
    json_body(
        post(&format!("UserFavoriteItems/{item}"), &lee, json!({}))
            .send()
            .await
            .unwrap(),
    )
    .await;
    let p = json_body(
        post(
            "Playlists",
            &lee,
            json!({"Name":"local shelf","Ids":[item]}),
        )
        .send()
        .await
        .unwrap(),
    )
    .await;
    let playlist = p["Id"].as_str().unwrap();
    assert_eq!(
        get(&format!("Playlists/{playlist}/Items"), &jules)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        json_body(
            get(&format!("Playlists/{playlist}/Items"), &lee)
                .send()
                .await
                .unwrap()
        )
        .await["Items"][0]["Id"],
        item
    );
    let quick = post("QuickConnect/Initiate", "", json!({}))
        .send()
        .await
        .unwrap();
    assert_eq!(quick.headers()[header::CACHE_CONTROL], "private, no-store");
    let quick = json_body(quick).await;
    let code = quick["Code"].as_str().unwrap();
    assert_eq!(
        json_body(
            post(
                &format!("QuickConnect/Authorize?code={code}"),
                &lee,
                json!({})
            )
            .send()
            .await
            .unwrap()
        )
        .await,
        true
    );
    let consume = || {
        post(
            "Users/AuthenticateWithQuickConnect",
            "",
            json!({"Secret":quick["Secret"]}),
        )
    };
    assert_eq!(
        json_body(consume().send().await.unwrap()).await["User"]["Id"],
        lee_id
    );
    assert_eq!(
        consume().send().await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );
    drop(server);
    let server = start(
        TcpListener::bind("127.0.0.1:0").await.unwrap(),
        router(App::new(config()).unwrap()),
    )
    .await;
    let r = client
        .get(jelly(&server.base, "UserItems/Resume"))
        .header("X-Emby-Token", &lee)
        .send()
        .await
        .unwrap();
    let persisted = json_body(r).await;
    assert_eq!(
        persisted["Items"][0]["UserData"]["PlaybackPositionTicks"],
        POSITION
    );
    assert_eq!(persisted["Items"][0]["UserData"]["IsFavorite"], true);
}

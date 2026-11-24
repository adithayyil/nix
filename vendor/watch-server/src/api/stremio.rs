use super::{
    App, Error, Reply,
    playback::{self, Input},
};
use crate::{addons::Extras, media::valid_id};
use axum::{
    Json, Router,
    extract::{OriginalUri, Path, State},
    http::{Method, header},
    routing::get,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use tower_http::cors::{Any, CorsLayer};

pub(super) fn routes() -> Router<App> {
    Router::new()
        .route("/stremio/{key}/manifest.json", get(manifest))
        .route("/stremio/{key}/{resource}/{kind}/{id}", get(resource))
        .route(
            "/stremio/{key}/{resource}/{kind}/{id}/{extra}",
            get(resource_extra),
        )
        .route("/p/{ticket}", get(playback::public_video))
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods([Method::GET, Method::HEAD])
                .allow_headers([header::RANGE, header::IF_RANGE])
                .expose_headers([
                    header::ACCEPT_RANGES,
                    header::CONTENT_RANGE,
                    header::CONTENT_LENGTH,
                    header::ETAG,
                ]),
        )
}

fn authorized(app: &App, key: &str) -> Reply<()> {
    let candidate: [u8; 32] = Sha256::digest(key.as_bytes()).into();
    if (32..=128).contains(&key.len())
        && app
            .stremio_key
            .is_some_and(|expected| bool::from(expected.ct_eq(&candidate)))
    {
        Ok(())
    } else {
        Err(Error::MISSING)
    }
}

async fn manifest(State(app): State<App>, Path(key): Path<String>) -> Reply<Json<Value>> {
    authorized(&app, &key)?;
    let catalogs: Vec<_> = app
        .addons
        .catalogs()
        .await
        .into_iter()
        .filter(|c| app.safe_payload(&c.title) && app.safe_payload(&c.stremio_id))
        .map(|c| json!({"id":c.stremio_id,"type":c.kind,"name":c.title,"extra":c.extras}))
        .collect();
    Ok(Json(
        json!({"id":format!("app.watch.{}", app.store.id),"name":"watch","version":env!("CARGO_PKG_VERSION"),
        "description":"Configured sources in one place","types":["movie","series"],"resources":["catalog","meta","stream","subtitles"],
        "catalogs":catalogs,"behaviorHints":{"configurable":false}}),
    ))
}

async fn resource(
    State(app): State<App>,
    Path((key, res, kind, file)): Path<(String, String, String, String)>,
) -> Reply<Json<Value>> {
    authorized(&app, &key)?;
    let id = file.strip_suffix(".json").ok_or(Error::MISSING)?;
    load(&app, &res, &kind, id, Vec::new()).await
}

async fn resource_extra(
    State(app): State<App>,
    Path((key, res, kind, id, _)): Path<(String, String, String, String, String)>,
    OriginalUri(uri): OriginalUri,
) -> Reply<Json<Value>> {
    authorized(&app, &key)?;
    let query = uri
        .path()
        .rsplit('/')
        .next()
        .and_then(|segment| segment.strip_suffix(".json"))
        .ok_or(Error::MISSING)?;
    if query.len() > 2048 {
        return Err(Error::INVALID);
    }
    let extra = url::form_urlencoded::parse(query.as_bytes())
        .into_owned()
        .take(12)
        .filter(|(k, v)| match k.as_ref() {
            "skip" => v.parse::<usize>().is_ok_and(|n| n <= 5000),
            "genre" | "search" => v.len() <= 140 && !v.chars().any(char::is_control),
            _ => false,
        })
        .collect::<Extras>();
    load(&app, &res, &kind, &id, extra).await
}

async fn load(app: &App, res: &str, kind: &str, id: &str, extra: Extras) -> Reply<Json<Value>> {
    if !matches!(kind, "movie" | "series") || !valid_id(id) {
        return Err(Error::MISSING);
    }
    let body = match res {
        "catalog" => {
            let c = app
                .addons
                .catalogs()
                .await
                .into_iter()
                .find(|c| c.kind == kind && c.stremio_id == id)
                .ok_or(Error::MISSING)?;
            json!({"metas": app.addons.page(&c, &extra).await?})
        }
        "meta" => json!({"meta": app.addons.metadata(kind, id).await.ok_or(Error::MISSING)?}),
        "subtitles" => {
            let subs: Vec<_> = playback::tracks(app, kind, id).await?.into_iter().map(|t| json!({"id":crate::config::fingerprint(t.url.as_str().as_bytes()),"lang":t.lang,"url":t.url})).collect();
            json!({"subtitles":subs})
        }
        "stream" => {
            let candidates = playback::candidates(app, kind, id, false).await?;
            let mut streams = Vec::new();
            for stream in candidates.iter().take(app.rules.limit) {
                let (url, headers, not_web_ready) = match &stream.input {
                    Input::Direct(url, headers) => (
                        url.clone(),
                        (!headers.is_empty()).then(|| json!({"request":headers})),
                        !headers.is_empty(),
                    ),
                    Input::Torrent(_) => (playback::ticket(app, stream).await, None, false),
                };
                let mut hints = serde_json::Map::new();
                if let Some(headers) = headers {
                    hints.insert("proxyHeaders".into(), headers);
                }
                if not_web_ready {
                    hints.insert("notWebReady".into(), json!(true));
                }
                if let Some(name) = &stream.filename {
                    hints.insert("filename".into(), json!(name));
                }
                if let Some(group) = &stream.binge_group {
                    hints.insert("bingeGroup".into(), json!(group));
                }
                if let Some(size) = stream.size {
                    hints.insert("videoSize".into(), json!(size));
                }
                let subs: Vec<_> = stream.subtitles.iter().map(|t| json!({"id":crate::config::fingerprint(t.url.as_str().as_bytes()),"lang":t.lang,"url":t.url})).collect();
                streams.push(json!({"name":format!("watch · {}", stream.source),"description":format!("{}\n{}",stream.label,stream.details),"url":url,"behaviorHints": hints,"subtitles":subs}));
            }
            json!({"streams":streams})
        }
        _ => return Err(Error::MISSING),
    };
    if !app.safe_payload(&body.to_string()) {
        return Err(Error::UPSTREAM);
    }
    Ok(Json(body))
}

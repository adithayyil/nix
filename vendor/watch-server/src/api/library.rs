use super::*;
use crate::{
    addons::{Catalog, Extras},
    media::{Id, Meta, UserData, genre_id, visible},
    store::{Entry, Playlist, Shelf},
};
use axum::extract::Path;
use futures_util::{StreamExt, stream};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

pub(super) fn routes() -> Router<App> {
    Router::new()
        .route("/UserViews", get(views))
        .route("/Items", get(items))
        .route("/Items/{id}", get(item).delete(delete_playlist))
        .route("/Items/{id}/Images/Primary", get(poster))
        .route(
            "/Items/{id}/Similar",
            get(|_: Auth| async { page(Vec::new(), 0) }),
        )
        .route("/Genres", get(genres))
        .route("/Search/Hints", get(hints))
        .route("/Shows/{id}/Seasons", get(seasons))
        .route("/Shows/{id}/Episodes", get(episodes))
        .route("/Shows/NextUp", get(next_up))
        .route("/UserItems/Resume", get(resume))
        .route("/UserFavoriteItems/{id}", post(favorite).delete(unfavorite))
        .route(
            "/UserPlayedItems/{id}",
            post(mark_played).delete(mark_unplayed),
        )
        .route(
            "/UserItems/{id}/UserData",
            get(user_data).post(edit_user_data),
        )
        .route("/UserItems/{id}/Rating", post(like).delete(unrate))
        .route(
            "/Users/{id}/Configuration",
            get(preferences).post(put_preferences_for),
        )
        .route("/Users/Configuration", post(put_preferences))
        .route("/Playlists", post(create_playlist))
        .route("/Playlists/{id}", post(rename_playlist))
        .route(
            "/Playlists/{id}/Items",
            get(playlist_items)
                .post(playlist_add)
                .delete(playlist_remove),
        )
        .route(
            "/Playlists/{id}/Items/{entry}/Move/{to}",
            post(playlist_move),
        )
        .route(
            "/MediaSegments/{id}",
            get(|_: Auth| async { page(Vec::new(), 0) }),
        )
}

async fn views(State(app): State<App>, _: Auth) -> Json<Value> {
    let items: Vec<_> = app
        .addons
        .catalogs()
        .await
        .into_iter()
        .filter(Catalog::can_browse)
        .map(|c| Item {
            id: c.jellyfin_id,
            name: c.title,
            kind: "CollectionFolder",
            collection_type: Some(if c.kind == "movie" {
                "movies"
            } else {
                "tvshows"
            }),
            ..Item::default()
        })
        .collect();
    let n = items.len();
    page(items, n)
}

pub(super) async fn metadata(app: &App, id: &Id) -> Option<Meta> {
    let (kind, raw) = id.resource();
    app.addons
        .metadata(kind, raw)
        .await
        .filter(|meta| app.safe_payload(&serde_json::to_string(meta).unwrap_or_default()))
}

async fn load(app: &App, id: &str) -> Option<Item> {
    let id = Id::parse(id)?;
    let meta = metadata(app, &id).await?;
    match &id {
        Id::Movie(_) | Id::Series(_) => Some(meta.item()),
        Id::Episode { .. } => meta.episodes().into_iter().find(|item| item.id == id.key()),
        Id::Season { .. } => meta.seasons().into_iter().find(|item| item.id == id.key()),
    }
}

async fn load_many(app: &App, ids: impl IntoIterator<Item = String>) -> Vec<Item> {
    let ids: Vec<_> = ids.into_iter().collect();
    stream::iter(ids)
        .map(|id| async move { load(app, &id).await })
        .buffered(12)
        .filter_map(std::future::ready)
        .collect()
        .await
}

async fn decorate(app: &App, owner: &str, items: &mut [Item]) -> Reply<()> {
    let mut states = app
        .store
        .user_data(owner.into(), items.iter().map(|i| i.id.clone()).collect())
        .await?;
    for item in items {
        item.user_data = Some(states.remove(&item.id).unwrap_or_default());
        item.image_tag();
    }
    Ok(())
}

fn allow_type(q: &Params, kind: &str) -> bool {
    q.get("includeitemtypes").is_none() || q.has("includeitemtypes", kind)
}

async fn catalog_items(app: &App, q: &Params, search: Option<&str>) -> Reply<Vec<Item>> {
    let mut catalogs = app.addons.catalogs().await;
    if let Some(id) = q.get("parentid") {
        catalogs.retain(|c| c.jellyfin_id == id);
    }
    catalogs.retain(|c| allow_type(q, if c.kind == "movie" { "Movie" } else { "Series" }));
    if search.is_some() {
        catalogs.retain(|c| c.extra("search").is_some());
        catalogs.truncate(16);
    } else {
        catalogs.retain(Catalog::can_browse);
        catalogs.truncate(4);
    }
    if catalogs.is_empty() {
        return Ok(Vec::new());
    }
    let mut seen = HashSet::new();
    let mut list = stream::iter(catalogs)
        .map(|c| async move {
            let mut extra = Extras::new();
            if let Some(search) = search {
                extra.push(("search".into(), search.into()));
            }
            if let Some(genre) = q
                .get("genreids")
                .and_then(|id| c.extra("genre")?.options.iter().find(|s| genre_id(s) == id))
            {
                extra.push(("genre".into(), genre.clone()));
            }
            if search.is_some() {
                app.addons.page(&c, &extra).await
            } else {
                app.addons.window(&c, &extra).await
            }
        })
        .buffered(12);
    let mut replied = false;
    let mut items = Vec::new();
    while let Some(batch) = list.next().await {
        if let Ok(batch) = batch {
            replied = true;
            for meta in batch {
                let item = meta.item();
                if app.safe_payload(&serde_json::to_string(&meta).unwrap_or_default())
                    && seen.insert(item.id.clone())
                {
                    items.push(item);
                }
            }
        }
    }
    if replied {
        Ok(items)
    } else {
        Err(Error::UPSTREAM)
    }
}

async fn items(State(app): State<App>, auth: Auth, Query(raw): Q) -> Reply<Json<Value>> {
    let q = Params::parse(raw);
    let offset = q.count("startindex", 0, 100_000);
    let limit = q.count("limit", 36, 200);
    if q.get("includeitemtypes")
        .is_some_and(|types| types.eq_ignore_ascii_case("Playlist"))
    {
        let items = app
            .store
            .playlists(auth.id, None)
            .await?
            .into_iter()
            .map(playlist_item)
            .collect::<Vec<_>>();
        let total = items.len();
        return Ok(page(
            items.into_iter().skip(offset).take(limit).collect(),
            total,
        ));
    }
    if q.get("ids").is_none() && q.get("parentid").is_none() && q.get("searchterm").is_none() {
        let shelf = if q.has("filters", "IsFavorite") {
            Some(Shelf::Favorite)
        } else if q.has("filters", "IsPlayed") {
            Some(Shelf::Played)
        } else {
            None
        };
        if let Some(shelf) = shelf {
            return shelf_items(&app, &auth, shelf, offset, limit, &q).await;
        }
    }
    let (raw_search, ids) = (q.get("searchterm").map(str::trim), q.list("ids", 64));
    if raw_search.is_some_and(|s| !(1..=140).contains(&s.len())) {
        return Ok(page(vec![], 0));
    }
    if q.get("personids").is_some() {
        return Ok(page(vec![], 0));
    }
    let mut items = if !ids.is_empty() {
        load_many(&app, ids).await
    } else {
        catalog_items(&app, &q, raw_search).await?
    };
    decorate(&app, &auth.id, &mut items).await?;
    items.retain(|i| {
        let data = i.user_data.as_ref().expect("decorated item");
        allow_type(&q, i.kind)
            && (!q.has("filters", "IsFavorite") || data.is_favorite)
            && (!q.has("filters", "IsPlayed") || data.played)
            && (!q.has("filters", "IsUnplayed") || !data.played)
            && q.get("minpremieredate")
                .is_none_or(|min| i.premiere_date.as_deref().is_some_and(|d| d >= min))
            && q.get("maxpremieredate")
                .is_none_or(|max| i.premiere_date.as_deref().is_some_and(|d| d <= max))
    });
    if let Some(sort) = q.get("sortby") {
        let sort = sort.to_ascii_lowercase();
        let order = |a: &Item, b: &Item| match sort.split(',').next().unwrap_or_default() {
            "sortname" | "name" => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            "premieredate" | "productionyear" => a
                .premiere_date
                .cmp(&b.premiere_date)
                .then(a.production_year.cmp(&b.production_year)),
            "communityrating" => a
                .community_rating
                .unwrap_or_default()
                .total_cmp(&b.community_rating.unwrap_or_default()),
            _ => std::cmp::Ordering::Equal,
        };
        items.sort_by(|a, b| {
            if q.has("sortorder", "descending") {
                order(b, a)
            } else {
                order(a, b)
            }
        });
    }
    let n = items.len();
    Ok(page(
        items.into_iter().skip(offset).take(limit).collect(),
        n,
    ))
}

async fn item(State(app): State<App>, auth: Auth, Path(id): Path<String>) -> Reply<Json<Item>> {
    let mut item = load(&app, &id).await.ok_or(Error::MISSING)?;
    decorate(&app, &auth.id, std::slice::from_mut(&mut item)).await?;
    Ok(Json(item))
}

async fn hints(State(app): State<App>, _: Auth, Query(raw): Q) -> Reply<Json<Value>> {
    let q = Params::parse(raw);
    let search = q
        .get("searchterm")
        .map(str::trim)
        .filter(|s| (1..=140).contains(&s.len()))
        .ok_or(Error::INVALID)?;
    let list = catalog_items(&app, &q, Some(search)).await?;
    let total = list.len();
    let list: Vec<_> = list.into_iter().take(q.count("limit", 7, 30)).map(|i| json!({"ItemId":i.id,"Name":i.name,"Type":i.kind,"ProductionYear":i.production_year})).collect();
    Ok(Json(json!({"SearchHints":list,"TotalRecordCount":total})))
}

async fn genres(State(app): State<App>, _: Auth, Query(raw): Q) -> Json<Value> {
    let q = Params::parse(raw);
    let id = q.get("parentid").unwrap_or_default();
    let values = app
        .addons
        .catalogs()
        .await
        .into_iter()
        .find(|c| c.jellyfin_id == id);
    let list: Vec<_> = values
        .as_ref()
        .and_then(|c| c.extra("genre"))
        .into_iter()
        .flat_map(|e| &e.options)
        .map(|name| Item {
            id: genre_id(name),
            name: name.clone(),
            kind: "Genre",
            ..Item::default()
        })
        .collect();
    let total = list.len();
    page(list, total)
}

async fn poster(State(app): State<App>, _: Auth, Path(id): Path<String>) -> Reply<Response> {
    let target = load(&app, &id)
        .await
        .and_then(|i| i.poster)
        .filter(|url| app.safe_payload(url))
        .ok_or(Error::MISSING)?;
    Ok((
        StatusCode::TEMPORARY_REDIRECT,
        [
            (header::LOCATION, target),
            (header::CACHE_CONTROL, "private, max-age=600".into()),
        ],
    )
        .into_response())
}

async fn show(app: &App, id: &str) -> Reply<Meta> {
    let Some(series @ Id::Series(_)) = Id::parse(id) else {
        return Err(Error::MISSING);
    };
    metadata(app, &series).await.ok_or(Error::MISSING)
}

async fn seasons(State(app): State<App>, auth: Auth, Path(id): Path<String>) -> Reply<Json<Value>> {
    let mut items = show(&app, &id).await?.seasons();
    decorate(&app, &auth.id, &mut items).await?;
    let total = items.len();
    Ok(page(items, total))
}

async fn episodes(
    State(app): State<App>,
    auth: Auth,
    Path(id): Path<String>,
    Query(raw): Q,
) -> Reply<Json<Value>> {
    let q = Params::parse(raw);
    let mut items = show(&app, &id).await?.episodes();
    if let Some(season) = q.get("seasonid") {
        let Some(Id::Season { series, number }) = Id::parse(season) else {
            return Err(Error::INVALID);
        };
        if Id::Series(series).key() != id {
            return Err(Error::INVALID);
        }
        items.retain(|item| item.parent_index_number == Some(number));
    }
    let total = items.len();
    let mut items: Vec<_> = items
        .into_iter()
        .skip(q.count("startindex", 0, 1500))
        .take(q.count("limit", 1000, 1000))
        .collect();
    decorate(&app, &auth.id, &mut items).await?;
    Ok(page(items, total))
}

async fn next_for(app: &App, user: &str, series: &str) -> Option<Item> {
    let mut items = show(app, series).await.ok()?.episodes();
    let now = now_iso();
    items.retain(|i| {
        i.parent_index_number != Some(0)
            && i.premiere_date
                .as_deref()
                .is_none_or(|date| date <= now.as_str())
    });
    decorate(app, user, &mut items).await.ok()?;
    let last = items
        .iter()
        .enumerate()
        .filter(|(_, i)| {
            i.user_data
                .as_ref()
                .is_some_and(|d| d.played || d.playback_position_ticks > 0)
        })
        .max_by_key(|(_, i)| {
            i.user_data
                .as_ref()
                .and_then(|d| d.last_played_date.as_deref())
        });
    let start = last.map_or(0, |(index, i)| {
        index + usize::from(i.user_data.as_ref().is_some_and(|d| d.played))
    });
    items
        .into_iter()
        .skip(start)
        .find(|i| i.user_data.as_ref().is_some_and(|d| !d.played))
}

async fn next_up(State(app): State<App>, auth: Auth, Query(raw): Q) -> Reply<Json<Value>> {
    let q = Params::parse(raw);
    let limit = q.count("limit", 12, 24);
    let ids = if let Some(id) = q.get("seriesid") {
        vec![id.to_string()]
    } else {
        let (watched, _) = app
            .store
            .shelf(auth.id.clone(), Shelf::Recent, 0, 160)
            .await?;
        let mut seen = HashSet::new();
        watched
            .into_iter()
            .filter_map(|(id, _)| match Id::parse(&id) {
                Some(Id::Episode { series, .. }) if seen.insert(series.clone()) => {
                    Some(Id::Series(series).key())
                }
                _ => None,
            })
            .take(limit)
            .collect()
    };
    let items: Vec<_> = stream::iter(ids)
        .map(|id| {
            let (app, user) = (&app, auth.id.as_str());
            async move { next_for(app, user, &id).await }
        })
        .buffered(8)
        .filter_map(std::future::ready)
        .collect()
        .await;
    let total = items.len();
    Ok(page(items, total))
}

async fn shelf_items(
    app: &App,
    auth: &Auth,
    shelf: Shelf,
    offset: usize,
    limit: usize,
    q: &Params,
) -> Reply<Json<Value>> {
    let (list, total) = app
        .store
        .shelf(auth.id.clone(), shelf, offset, limit)
        .await?;
    let list = stream::iter(list)
        .map(|(id, data)| async move {
            let mut item = load(app, &id).await?;
            if !allow_type(q, item.kind) {
                return None;
            }
            item.user_data = Some(data);
            item.image_tag();
            Some(item)
        })
        .buffered(12)
        .filter_map(std::future::ready)
        .collect()
        .await;
    Ok(page(list, total))
}

async fn resume(State(app): State<App>, auth: Auth, Query(raw): Q) -> Reply<Json<Value>> {
    let q = Params::parse(raw);
    shelf_items(
        &app,
        &auth,
        Shelf::Resume,
        q.count("startindex", 0, 100_000),
        q.count("limit", 24, 100),
        &q,
    )
    .await
}

pub(super) fn now_iso() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_default()
}

fn media_key(id: &str) -> Reply<String> {
    Id::parse(id)
        .map(|id| id.key())
        .filter(|canon| canon == id)
        .ok_or(Error::MISSING)
}

async fn edit(
    app: &App,
    auth: Auth,
    id: String,
    touched: bool,
    patch: impl FnOnce(&mut UserData) + Send + 'static,
) -> Reply<Json<UserData>> {
    Ok(Json(
        app.store
            .update_item(auth.id, media_key(&id)?, touched, patch)
            .await?,
    ))
}

async fn user_data(
    State(app): State<App>,
    auth: Auth,
    Path(id): Path<String>,
) -> Reply<Json<UserData>> {
    let id = media_key(&id)?;
    Ok(Json(
        app.store
            .user_data(auth.id, vec![id.clone()])
            .await?
            .remove(&id)
            .unwrap_or_default(),
    ))
}

async fn favorite(
    State(app): State<App>,
    auth: Auth,
    Path(id): Path<String>,
) -> Reply<Json<UserData>> {
    edit(&app, auth, id, false, |d| d.is_favorite = true).await
}
async fn unfavorite(
    State(app): State<App>,
    auth: Auth,
    Path(id): Path<String>,
) -> Reply<Json<UserData>> {
    edit(&app, auth, id, false, |d| d.is_favorite = false).await
}
async fn mark_played(
    State(app): State<App>,
    auth: Auth,
    Path(id): Path<String>,
) -> Reply<Json<UserData>> {
    edit(&app, auth, id, true, complete).await
}
async fn mark_unplayed(
    State(app): State<App>,
    auth: Auth,
    Path(id): Path<String>,
) -> Reply<Json<UserData>> {
    edit(&app, auth, id, false, |d| {
        d.played = false;
        d.playback_position_ticks = 0;
        d.play_count = 0;
        d.last_played_date = None;
    })
    .await
}

pub(super) fn complete(d: &mut UserData) {
    if !d.played {
        d.play_count = d.play_count.saturating_add(1);
    }
    d.played = true;
    d.playback_position_ticks = 0;
    d.last_played_date = Some(now_iso());
}

async fn like(
    State(app): State<App>,
    auth: Auth,
    Path(id): Path<String>,
    Query(raw): Q,
) -> Reply<Json<UserData>> {
    let yes = Params::parse(raw)
        .get("likes")
        .and_then(|s| s.parse().ok())
        .ok_or(Error::INVALID)?;
    edit(&app, auth, id, false, move |d| d.likes = Some(yes)).await
}
async fn unrate(
    State(app): State<App>,
    auth: Auth,
    Path(id): Path<String>,
) -> Reply<Json<UserData>> {
    edit(&app, auth, id, false, |d| {
        d.rating = None;
        d.likes = None;
    })
    .await
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct DataPatch {
    playback_position_ticks: Option<u64>,
    rating: Option<u8>,
}
async fn edit_user_data(
    State(app): State<App>,
    auth: Auth,
    Path(id): Path<String>,
    Json(patch): Json<DataPatch>,
) -> Reply<Json<UserData>> {
    if patch.rating.is_some_and(|v| v > 10)
        || patch
            .playback_position_ticks
            .is_some_and(|v| v > playback::MAX_TICKS)
    {
        return Err(Error::INVALID);
    }
    edit(&app, auth, id, false, move |data| {
        if let Some(pos) = patch.playback_position_ticks {
            data.playback_position_ticks = pos;
        }
        if let Some(rating) = patch.rating {
            data.rating = Some(rating);
        }
    })
    .await
}

async fn preferences(
    State(app): State<App>,
    auth: Auth,
    Path(id): Path<String>,
) -> Reply<Json<Value>> {
    if auth.id != id {
        return Err(Error::FORBIDDEN);
    }
    Ok(Json(app.store.preferences(auth.id).await?))
}

async fn put_preferences(
    State(app): State<App>,
    auth: Auth,
    Json(prefs): Json<Value>,
) -> Reply<StatusCode> {
    if !prefs.is_object() || prefs.to_string().len() > 8192 {
        return Err(Error::INVALID);
    }
    app.store.save_preferences(auth.id, prefs).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn put_preferences_for(
    app: State<App>,
    auth: Auth,
    Path(id): Path<String>,
    prefs: Json<Value>,
) -> Reply<StatusCode> {
    if auth.id != id {
        return Err(Error::FORBIDDEN);
    }
    put_preferences(app, auth, prefs).await
}

fn playlist_item(p: Playlist) -> Item {
    Item {
        id: p.id,
        name: p.name,
        kind: "Playlist",
        child_count: Some(p.items.len()),
        ..Item::default()
    }
}

async fn playlist_items(
    State(app): State<App>,
    auth: Auth,
    Path(id): Path<String>,
    Query(raw): Q,
) -> Reply<Json<Value>> {
    let q = Params::parse(raw);
    let p = app
        .store
        .playlists(auth.id.clone(), Some(id))
        .await?
        .pop()
        .ok_or(Error::MISSING)?;
    let total = p.items.len();
    let mut list: Vec<_> = stream::iter(
        p.items
            .into_iter()
            .skip(q.count("startindex", 0, 1000))
            .take(q.count("limit", 100, 250)),
    )
    .map(|entry| {
        let app = &app;
        async move {
            let mut i = load(app, &entry.item).await?;
            i.playlist_item_id = Some(entry.id);
            Some(i)
        }
    })
    .buffered(12)
    .filter_map(std::future::ready)
    .collect()
    .await;
    decorate(&app, &auth.id, &mut list).await?;
    Ok(page(list, total))
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct NewPlaylist {
    name: String,
    #[serde(default)]
    ids: Vec<String>,
    user_id: Option<String>,
}

fn playlist_entries(ids: Vec<String>) -> Reply<Vec<Entry>> {
    ids.into_iter()
        .map(|id| {
            Ok(Entry {
                id: Uuid::new_v4().simple().to_string(),
                item: media_key(&id)?,
            })
        })
        .collect()
}

async fn create_playlist(
    State(app): State<App>,
    auth: Auth,
    Json(p): Json<NewPlaylist>,
) -> Reply<Json<Value>> {
    if p.user_id.is_some_and(|id| id != auth.id) {
        return Err(Error::FORBIDDEN);
    }
    let name = visible(&p.name, 100);
    if name.is_empty() || p.ids.len() > 100 {
        return Err(Error::INVALID);
    }
    let id = app
        .store
        .create_playlist(auth.id, name, playlist_entries(p.ids)?)
        .await?
        .ok_or(Error::INVALID)?;
    Ok(Json(json!({"Id":id})))
}

async fn change_playlist(
    app: &App,
    auth: Auth,
    id: String,
    f: impl FnOnce(&mut String, &mut Vec<Entry>) -> bool + Send + 'static,
) -> Reply<StatusCode> {
    if app.store.edit_playlist(auth.id, id, f).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(Error::MISSING)
    }
}

async fn rename_playlist(
    State(app): State<App>,
    auth: Auth,
    Path(id): Path<String>,
    Json(p): Json<NewPlaylist>,
) -> Reply<StatusCode> {
    let new = visible(&p.name, 100);
    if new.is_empty() {
        return Err(Error::INVALID);
    }
    change_playlist(&app, auth, id, move |name, _| {
        *name = new;
        true
    })
    .await
}
async fn playlist_add(
    State(app): State<App>,
    auth: Auth,
    Path(id): Path<String>,
    Query(raw): Q,
) -> Reply<StatusCode> {
    let new = playlist_entries(Params::parse(raw).list("ids", 100))?;
    if new.is_empty() {
        return Err(Error::INVALID);
    }
    change_playlist(&app, auth, id, move |_, items| {
        if items.len() + new.len() > 250 {
            return false;
        }
        items.extend(new);
        true
    })
    .await
}
async fn playlist_remove(
    State(app): State<App>,
    auth: Auth,
    Path(id): Path<String>,
    Query(raw): Q,
) -> Reply<StatusCode> {
    let ids = Params::parse(raw).list("entryids", 250);
    change_playlist(&app, auth, id, move |_, items| {
        items.retain(|e| !ids.contains(&e.id));
        true
    })
    .await
}
async fn playlist_move(
    State(app): State<App>,
    auth: Auth,
    Path((id, entry, to)): Path<(String, String, usize)>,
) -> Reply<StatusCode> {
    change_playlist(&app, auth, id, move |_, items| {
        let Some(from) = items.iter().position(|entry_item| entry_item.id == entry) else {
            return false;
        };
        let entry = items.remove(from);
        items.insert(to.min(items.len()), entry);
        true
    })
    .await
}
async fn delete_playlist(
    State(app): State<App>,
    auth: Auth,
    Path(id): Path<String>,
) -> Reply<StatusCode> {
    if app.store.delete_playlist(auth.id, id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(Error::MISSING)
    }
}

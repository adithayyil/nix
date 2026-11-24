use crate::{
    addons::{Hints, Offer, RawStream},
    net::{Net, UpResult, Upstream, follow, request_error, web_url},
};
use axum::http::{HeaderMap, Method, StatusCode, header};
use moka::future::Cache;
use regex::Regex;
use reqwest::{RequestBuilder, Response, multipart::Form};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::HashSet,
    sync::{Arc, LazyLock},
    time::Duration,
};
use url::Url;
use zeroize::Zeroizing;

#[derive(Clone)]
pub struct TorBox {
    net: Net,
    key: Arc<Zeroizing<String>>,
    api: Url,
    search_api: Url,
    local: bool,
    search: Cache<String, Arc<Vec<Hit>>>,
    attached: Cache<String, Arc<Download>>,
    links: Cache<(u64, u32), Url>,
}

#[derive(Clone, Debug)]
pub struct Torrent {
    pub hash: String,
    pub file_idx: Option<u32>,
    pub filename: Option<String>,
    pub episode: Option<(u32, u32)>,
    pub is_series: bool,
}

#[derive(Deserialize)]
struct Envelope<T> {
    success: bool,
    data: Option<T>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Found {
    torrents: Option<Vec<Hit>>,
}

#[derive(Deserialize)]
struct Hit {
    hash: String,
    title: Option<String>,
    raw_title: Option<String>,
    size: Option<Value>,
    cached: Option<bool>,
    owned: Option<bool>,
}

#[derive(Deserialize)]
struct Created {
    torrent_id: Option<u64>,
}

#[derive(Clone, Deserialize)]
struct Download {
    id: u64,
    hash: Option<String>,
    download_finished: Option<bool>,
    download_present: Option<bool>,
    download_state: Option<String>,
    files: Option<Vec<File>>,
}

#[derive(Clone, Deserialize)]
struct File {
    id: u32,
    name: Option<String>,
    short_name: Option<String>,
    size: Option<u64>,
}

impl File {
    fn name(&self) -> &str {
        self.short_name
            .as_deref()
            .or(self.name.as_deref())
            .unwrap_or_default()
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
    }
    fn video(&self) -> bool {
        let lower = self.name().to_ascii_lowercase();
        lower.rsplit_once('.').is_some_and(|(_, ext)| {
            matches!(
                ext,
                "mkv"
                    | "mp4"
                    | "m4v"
                    | "webm"
                    | "avi"
                    | "mov"
                    | "mpeg"
                    | "mpg"
                    | "ts"
                    | "m2ts"
                    | "wmv"
            )
        }) && !lower
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|w| matches!(w, "sample" | "trailer"))
    }
}

impl Download {
    fn ready(&self) -> bool {
        self.download_state
            .as_deref()
            .is_some_and(|s| s.eq_ignore_ascii_case("cached"))
            || (self.download_finished == Some(true) && self.download_present != Some(false))
    }
}

impl TorBox {
    pub fn new(net: Net, key: Zeroizing<String>) -> Self {
        Self::at(
            net,
            key,
            Url::parse("https://api.torbox.app/v1/api/torrents/").unwrap(),
            Url::parse("https://search-api.torbox.app/").unwrap(),
            false,
        )
    }

    pub(crate) fn at(
        net: Net,
        key: Zeroizing<String>,
        api: Url,
        search_api: Url,
        local: bool,
    ) -> Self {
        Self {
            net,
            key: Arc::new(key),
            api,
            search_api,
            local,
            search: Cache::builder()
                .max_capacity(128)
                .time_to_live(Duration::from_secs(90))
                .build(),
            attached: Cache::builder()
                .max_capacity(1024)
                .time_to_live(Duration::from_secs(600))
                .build(),
            links: Cache::builder()
                .max_capacity(1024)
                .time_to_live(Duration::from_secs(1200))
                .build(),
        }
    }

    fn get(&self, cmd: &str) -> RequestBuilder {
        self.net
            .client(self.local)
            .get(self.api.join(cmd).expect("fixed TorBox route"))
            .bearer_auth(self.key.as_str())
    }

    async fn data<T: serde::de::DeserializeOwned>(&self, req: RequestBuilder) -> UpResult<T> {
        let result: Envelope<T> = self.net.json(req).await?;
        if result.success {
            result.data.ok_or(Upstream::Invalid)
        } else {
            Err(Upstream::Failed)
        }
    }

    pub async fn offers(&self, kind: &str, id: &str) -> UpResult<Vec<Offer>> {
        let (base, episode) = if kind == "movie" {
            (id, None)
        } else if let Some((base, episode)) = episode(id) {
            (base, Some(episode))
        } else {
            return Ok(Vec::new());
        };
        if !base.strip_prefix("tt").is_some_and(|digits| {
            (5..=12).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit())
        }) {
            return Ok(Vec::new());
        }
        let key = format!("{kind}:{id}");
        let hits = self
            .search
            .try_get_with(key, async {
                let mut url = self
                    .search_api
                    .join(&format!("torrents/imdb_id:{base}"))
                    .map_err(|_| Upstream::Invalid)?;
                url.query_pairs_mut().extend_pairs([
                    ("check_cache", "true"),
                    ("check_owned", "true"),
                    ("metadata", "false"),
                ]);
                if let Some((season, ep)) = episode {
                    url.query_pairs_mut()
                        .append_pair("season", &season.to_string())
                        .append_pair("episode", &ep.to_string());
                }
                let Found { torrents } = self
                    .data(
                        self.net
                            .client(self.local)
                            .get(url)
                            .bearer_auth(self.key.as_str()),
                    )
                    .await?;
                let hits = torrents
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|hit| hit.cached == Some(true) || hit.owned == Some(true))
                    .take(120)
                    .collect();
                Ok::<_, Upstream>(Arc::new(hits))
            })
            .await
            .map_err(|err| *err)?;
        Ok(hits
            .iter()
            .map(|hit| Offer {
                source: "TorBox".into(),
                raw: RawStream {
                    name: hit.title.clone(),
                    description: hit.raw_title.clone(),
                    info_hash: Some(hit.hash.clone()),
                    behavior_hints: Some(Hints {
                        video_size: hit.size.clone(),
                        ..Hints::default()
                    }),
                    ..RawStream::default()
                },
                node: None,
            })
            .collect())
    }

    pub async fn cached(&self, hashes: &[String]) -> UpResult<HashSet<String>> {
        if hashes.is_empty() {
            return Ok(HashSet::new());
        }
        let mut cached = HashSet::new();
        let mut any_success = false;
        let mut failure = Upstream::Failed;
        for group in hashes.chunks(65).take(3) {
            let req = self.get("checkcached").query(&[
                ("hash", group.join(",").as_str()),
                ("format", "list"),
                ("list_files", "false"),
            ]);
            let reply: Envelope<Value> = match self.net.json(req).await {
                Ok(val) => val,
                Err(err) => {
                    failure = err;
                    continue;
                }
            };
            if !reply.success {
                continue;
            }
            any_success = true;
            match reply.data {
                Some(Value::Array(entries)) => {
                    for entry in entries {
                        if let Some(id) = entry
                            .as_str()
                            .or_else(|| entry.get("hash").and_then(Value::as_str))
                            .and_then(hash)
                        {
                            cached.insert(id);
                        }
                    }
                }
                Some(Value::Object(entries)) => {
                    for (id, entry) in entries {
                        if !entry.is_null()
                            && entry.as_bool() != Some(false)
                            && let Some(id) = hash(&id)
                        {
                            cached.insert(id);
                        }
                    }
                }
                _ => (),
            }
        }
        if any_success {
            Ok(cached)
        } else {
            Err(failure)
        }
    }

    async fn download(&self, hash: &str) -> UpResult<Arc<Download>> {
        self.attached
            .try_get_with_by_ref(hash, async {
                let mut availability = self.cached(&[hash.to_owned()]).await?;
                if !availability.remove(hash) {
                    return Err(Upstream::Rejected(StatusCode::NOT_FOUND));
                }
                let url = self.api.join("createtorrent").unwrap();
                let request = self
                    .net
                    .client(self.local)
                    .post(url)
                    .bearer_auth(self.key.as_str())
                    .multipart(
                        Form::new()
                            .text("magnet", format!("magnet:?xt=urn:btih:{hash}"))
                            .text("seed", "0")
                            .text("allow_zip", "false"),
                    );
                let created: UpResult<Envelope<Created>> = self.net.json(request).await;
                let id = match created {
                    Ok(reply) if reply.success || reply.data.is_some() => {
                        reply.data.and_then(|d| d.torrent_id)
                    }
                    Err(Upstream::Rejected(StatusCode::CONFLICT | StatusCode::BAD_REQUEST))
                    | Ok(_) => None,
                    Err(err) => return Err(err),
                };
                let Some(id) = id else {
                    let list: Vec<Download> = self
                        .data(
                            self.get("mylist")
                                .query(&[("limit", "200"), ("bypass_cache", "true")]),
                        )
                        .await?;
                    return list
                        .into_iter()
                        .find(|d| {
                            d.hash
                                .as_deref()
                                .is_some_and(|s| s.eq_ignore_ascii_case(hash))
                                && d.ready()
                        })
                        .map(Arc::new)
                        .ok_or(Upstream::Failed);
                };
                for attempt in 0..3 {
                    if attempt > 0 {
                        tokio::time::sleep(Duration::from_millis(500)).await;
                    }
                    let download: UpResult<Download> = self
                        .data(
                            self.get("mylist").query(&[
                                ("id", id.to_string().as_str()),
                                ("bypass_cache", "true"),
                            ]),
                        )
                        .await;
                    if let Ok(d) = download
                        && d.id == id
                        && d.hash
                            .as_deref()
                            .is_some_and(|s| s.eq_ignore_ascii_case(hash))
                        && d.ready()
                        && d.files.as_ref().is_some_and(|f| !f.is_empty())
                    {
                        return Ok(Arc::new(d));
                    }
                }
                Err(Upstream::Failed)
            })
            .await
            .map_err(|err| *err)
    }

    async fn link(&self, key: (u64, u32)) -> UpResult<Url> {
        self.links
            .try_get_with(key, async {
                let req = self.get("requestdl").query(&[
                    ("torrent_id", key.0.to_string().as_str()),
                    ("file_id", key.1.to_string().as_str()),
                    ("token", self.key.as_str()),
                    ("zip_link", "false"),
                    ("redirect", "false"),
                ]);
                let raw: String = self.data(req).await?;
                Url::parse(&raw)
                    .ok()
                    .filter(|url| self.cdn(url))
                    .ok_or(Upstream::Invalid)
            })
            .await
            .map_err(|err| *err)
    }

    pub async fn fetch(
        &self,
        torrent: &Torrent,
        method: &Method,
        headers: &HeaderMap,
    ) -> UpResult<Response> {
        let download = self.download(&torrent.hash).await?;
        let file = choose_file(download.files.as_deref().unwrap_or_default(), torrent)
            .ok_or(Upstream::Rejected(StatusCode::NOT_FOUND))?;
        let key = (download.id, file.id);
        for attempt in 0..2 {
            let mut url = self.link(key).await?;
            for _ in 0..4 {
                if !self.cdn(&url) {
                    return Err(Upstream::Invalid);
                }
                let mut req = self
                    .net
                    .client(self.local)
                    .request(method.clone(), url.clone())
                    .header(header::ACCEPT_ENCODING, "identity");
                for header in [header::RANGE, header::IF_RANGE] {
                    if let Some(value) = headers.get(&header) {
                        req = req.header(header, value);
                    }
                }
                let response = req.send().await.map_err(request_error)?;
                if let Some(next) = follow(&url, &response)? {
                    url = next;
                    continue;
                }
                if attempt == 0
                    && matches!(
                        response.status(),
                        StatusCode::UNAUTHORIZED
                            | StatusCode::FORBIDDEN
                            | StatusCode::NOT_FOUND
                            | StatusCode::GONE
                    )
                {
                    self.links.invalidate(&key).await;
                    break;
                }
                return Ok(response);
            }
        }
        Err(Upstream::Failed)
    }

    fn cdn(&self, url: &Url) -> bool {
        web_url(url, self.local)
            && if self.local {
                url.origin() == self.api.origin()
            } else {
                url.host_str()
                    .is_some_and(|host| host == "tb-cdn.io" || host.ends_with(".tb-cdn.io"))
            }
    }

    pub fn contains_secret(&self, s: &str) -> bool {
        s.contains(self.key.as_str())
    }
}

pub fn hash(s: &str) -> Option<String> {
    if s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Some(s.to_ascii_lowercase());
    }
    if s.len() != 32 {
        return None;
    }
    let (mut acc, mut bits, mut out) = (0_u32, 0, String::with_capacity(40));
    for b in s.bytes().map(|b| b.to_ascii_uppercase()) {
        let n = match b {
            b'A'..=b'Z' => b - b'A',
            b'2'..=b'7' => b - b'2' + 26,
            _ => return None,
        };
        acc = (acc << 5) | u32::from(n);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            use std::fmt::Write;
            let _ = write!(out, "{:02x}", (acc >> bits) as u8);
        }
    }
    Some(out)
}

pub fn magnet(s: &str) -> Option<String> {
    let url = Url::parse(s).ok().filter(|u| u.scheme() == "magnet")?;
    url.query_pairs().find_map(|(k, v)| {
        if k == "xt" {
            hash(v.strip_prefix("urn:btih:")?)
        } else {
            None
        }
    })
}

pub fn episode(id: &str) -> Option<(&str, (u32, u32))> {
    let (prefix, ep) = id.rsplit_once(':')?;
    let (id, season) = prefix.rsplit_once(':')?;
    Some((id, (season.parse().ok()?, ep.parse().ok()?)))
}

static EPISODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?:^|[^a-z0-9])(?:s(\d{1,3})[. _-]*e(\d{1,4})|(\d{1,3})x(\d{1,4}))(?:[^0-9]|$)",
    )
    .unwrap()
});

fn choose_file<'a>(files: &'a [File], torrent: &Torrent) -> Option<&'a File> {
    let eligible: Vec<_> = files.iter().filter(|file| file.video()).collect();
    let by_name = torrent.filename.as_deref().and_then(|name| {
        let name = name.rsplit(['/', '\\']).next()?;
        eligible
            .iter()
            .copied()
            .find(|f| f.name().eq_ignore_ascii_case(name))
    });
    let by_index = torrent
        .file_idx
        .and_then(|idx| eligible.iter().copied().find(|f| f.id == idx));
    if torrent.is_series {
        if eligible.len() == 1 {
            let file = eligible[0];
            let numbered = episode_number(file.name());
            return if torrent.episode.is_some() && numbered.is_some() && torrent.episode != numbered
            {
                None
            } else {
                Some(file)
            };
        }
        if let Some(ep) = torrent.episode {
            let matches = |f: &&File| episode_number(f.name()) == Some(ep);
            return by_name
                .filter(matches)
                .or(by_index.filter(matches))
                .or_else(|| eligible.into_iter().filter(matches).max_by_key(|f| f.size));
        }
        return by_name.or(by_index);
    }
    by_name
        .or(by_index)
        .or_else(|| eligible.into_iter().max_by_key(|f| f.size))
}

fn episode_number(name: &str) -> Option<(u32, u32)> {
    let caps = EPISODE.captures(name)?;
    Some((
        caps.get(1).or_else(|| caps.get(3))?.as_str().parse().ok()?,
        caps.get(2).or_else(|| caps.get(4))?.as_str().parse().ok()?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_season_pack_does_not_fall_back_to_the_largest_episode() {
        let files: Vec<File> = serde_json::from_str(r#"[{"id":2,"name":"s/Series.S01E02.mkv","size":2000},{"id":3,"name":"s/Series.S01E03.mkv","size":2500},{"id":6,"name":"s/Sample.S01E01.mkv","size":100}]"#).unwrap();
        let mut torrent = Torrent {
            hash: String::new(),
            file_idx: Some(3),
            filename: None,
            is_series: true,
            episode: Some((1, 2)),
        };
        assert_eq!(choose_file(&files, &torrent).unwrap().id, 2);
        torrent.episode = Some((1, 1));
        assert!(choose_file(&files, &torrent).is_none());
        assert!(choose_file(&files[..1], &torrent).is_none());
    }
    #[test]
    fn recognizes_hashes_and_magnets() {
        let hex = "0000000000000000000000000000000000000000";
        assert_eq!(
            hash("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA").as_deref(),
            Some(hex)
        );
        assert_eq!(
            magnet(&format!("magnet:?xt=urn:btih:{hex}")).as_deref(),
            Some(hex)
        );
        assert!(magnet("file://tmp/test").is_none());
    }
}

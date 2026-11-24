use crate::{
    config::{AddonConfig, fingerprint},
    media::{Meta, safe_http, valid_id, visible},
    net::{Net, UpResult, Upstream},
};
use bytes::Bytes;
use futures_util::{StreamExt, stream};
use moka::future::Cache;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
    time::Duration,
};
use url::{Url, form_urlencoded};

pub type Extras = Vec<(String, String)>;

#[derive(Clone)]
pub struct Addons {
    nodes: Vec<Arc<Node>>,
    net: Net,
    manifests: Cache<Url, Arc<Manifest>>,
    data: Cache<Url, Bytes>,
}

pub struct Node {
    id: String,
    url: Url,
    allow_private: bool,
}

impl Node {
    fn local(&self) -> Option<&Url> {
        self.allow_private.then_some(&self.url)
    }
}

#[derive(Deserialize)]
#[serde(default)]
struct Manifest {
    name: String,
    types: Vec<String>,
    resources: Vec<Resource>,
    catalogs: Vec<CatalogSpec>,
}

impl Default for Manifest {
    fn default() -> Self {
        Self {
            name: "addon".into(),
            types: Vec::new(),
            resources: Vec::new(),
            catalogs: Vec::new(),
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Resource {
    Plain(String),
    Named {
        name: String,
        #[serde(default)]
        types: Vec<String>,
        #[serde(default, rename = "idPrefixes")]
        id_prefixes: Vec<String>,
    },
    Unknown(serde::de::IgnoredAny),
}

impl Manifest {
    fn supports(&self, resource: &str, kind: &str, id: &str) -> bool {
        self.resources.iter().any(|r| match r {
            Resource::Plain(name) => {
                name == resource && (self.types.is_empty() || self.types.iter().any(|t| t == kind))
            }
            Resource::Named {
                name,
                types,
                id_prefixes,
            } => {
                name == resource
                    && (types.is_empty() || types.iter().any(|t| t == kind))
                    && (id_prefixes.is_empty()
                        || id_prefixes.iter().any(|prefix| id.starts_with(prefix)))
            }
            Resource::Unknown(_) => false,
        })
    }
}

#[derive(Clone, Deserialize)]
struct CatalogSpec {
    #[serde(rename = "type")]
    kind: String,
    id: String,
    name: Option<String>,
    #[serde(default)]
    extra: Vec<Extra>,
    #[serde(default, rename = "extraSupported")]
    extra_supported: Vec<String>,
    #[serde(default, rename = "extraRequired")]
    extra_required: Vec<String>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Extra {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    #[serde(default)]
    pub is_required: bool,
}

#[derive(Clone)]
pub struct Catalog {
    node: Arc<Node>,
    pub id: String,
    pub kind: String,
    pub title: String,
    pub stremio_id: String,
    pub jellyfin_id: String,
    pub extras: Vec<Extra>,
}

impl Catalog {
    pub fn extra(&self, name: &str) -> Option<&Extra> {
        self.extras.iter().find(|e| e.name == name)
    }
    pub fn can_browse(&self) -> bool {
        !self
            .extras
            .iter()
            .any(|e| e.is_required && (e.name != "genre" || e.options.is_empty()))
    }
    fn accept(&self, extras: &Extras) -> Option<Extras> {
        let mut out = Extras::new();
        for e in &self.extras {
            let provided = extras.iter().find(|(k, _)| *k == e.name).map(|(_, v)| v);
            match provided {
                Some(value) if e.options.is_empty() || e.options.contains(value) => {
                    out.push((e.name.clone(), value.clone()))
                }
                _ if e.is_required && e.name == "genre" => {
                    out.push((e.name.clone(), e.options.first()?.clone()))
                }
                _ if e.is_required => return None,
                _ => (),
            }
        }
        Some(out)
    }
}

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RawStream {
    pub name: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub url: Option<String>,
    pub info_hash: Option<String>,
    pub file_idx: Option<u32>,
    pub behavior_hints: Option<Hints>,
    pub subtitles: Option<Vec<RawSubtitle>>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Hints {
    pub file_name: Option<String>,
    #[serde(alias = "filename")]
    pub filename_hint: Option<String>,
    pub video_size: Option<Value>,
    pub binge_group: Option<String>,
    pub proxy_headers: Option<ProxyHeaders>,
}

impl Hints {
    pub fn filename(&self) -> Option<&str> {
        self.filename_hint.as_deref().or(self.file_name.as_deref())
    }
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct ProxyHeaders {
    pub request: BTreeMap<String, String>,
}

#[derive(Clone, Deserialize)]
pub struct RawSubtitle {
    pub lang: String,
    pub url: String,
}

#[derive(Clone)]
pub struct Track {
    pub lang: String,
    pub url: Url,
    pub local_origin: Option<Url>,
}

pub struct Offer {
    pub source: String,
    pub raw: RawStream,
    pub node: Option<Arc<Node>>,
}

impl Offer {
    pub fn http(&self, raw: &str) -> Option<Url> {
        safe_http(raw, self.node.as_ref().and_then(|n| n.local()))
    }
    pub fn track(&self, subtitle: RawSubtitle) -> Option<Track> {
        make_track(subtitle, self.node.as_ref().and_then(|n| n.local()))
    }
}

impl Addons {
    pub fn new(configured: Vec<AddonConfig>, net: Net) -> Self {
        let nodes = configured
            .into_iter()
            .map(|c| {
                Arc::new(Node {
                    id: c.id,
                    url: c.manifest.expect("validated manifest"),
                    allow_private: c.allow_private,
                })
            })
            .collect();
        Self {
            nodes,
            net,
            manifests: Cache::builder()
                .max_capacity(32)
                .time_to_live(Duration::from_secs(900))
                .build(),
            data: Cache::builder()
                .weigher(|url: &Url, body: &Bytes| (url.as_str().len() + body.len()) as u32)
                .max_capacity(32 * 1024 * 1024)
                .time_to_live(Duration::from_secs(90))
                .build(),
        }
    }

    async fn manifest(&self, n: &Node) -> UpResult<Arc<Manifest>> {
        let net = &self.net;
        self.manifests
            .try_get_with(n.url.clone(), async {
                net.json::<Manifest>(net.client(n.allow_private).get(n.url.clone()))
                    .await
                    .map(Arc::new)
            })
            .await
            .map_err(|err| *err)
    }

    async fn manifests(&self) -> Vec<(Arc<Node>, Arc<Manifest>)> {
        stream::iter(self.nodes.clone())
            .map(|node| async move { self.manifest(&node).await.ok().map(|m| (node, m)) })
            .buffered(16)
            .filter_map(std::future::ready)
            .collect()
            .await
    }

    pub async fn catalogs(&self) -> Vec<Catalog> {
        let mut catalogs = Vec::new();
        let mut seen = HashSet::new();
        for (node, manifest) in self.manifests().await {
            for c in manifest.catalogs.iter().take(48) {
                if !matches!(c.kind.as_str(), "movie" | "series") || !valid_id(&c.id) {
                    continue;
                }
                let stremio_id = format!("{}--{}", node.id, c.id);
                if !seen.insert((c.kind.clone(), stremio_id.clone())) {
                    continue;
                }
                let mut extras = c
                    .extra
                    .iter()
                    .filter(|e| valid_id(&e.name))
                    .take(16)
                    .cloned()
                    .collect::<Vec<_>>();
                for key in c.extra_supported.iter().chain(&c.extra_required) {
                    if !extras.iter().any(|e| e.name == *key) && valid_id(key) && extras.len() < 16
                    {
                        extras.push(Extra {
                            name: key.clone(),
                            options: Vec::new(),
                            is_required: c.extra_required.contains(key),
                        });
                    }
                }
                if extras.iter().any(|e| {
                    e.is_required && !matches!(e.name.as_str(), "genre" | "search" | "skip")
                }) {
                    continue;
                }
                for e in &mut extras {
                    e.options.retain(|o| {
                        (1..=100).contains(&o.len()) && !o.chars().any(char::is_control)
                    });
                    e.options.truncate(150);
                }
                extras.retain(|e| matches!(e.name.as_str(), "genre" | "search" | "skip"));
                let name = visible(c.name.as_deref().unwrap_or(&manifest.name), 80);
                catalogs.push(Catalog {
                    jellyfin_id: format!(
                        "c-{}",
                        &fingerprint(format!("{}:{stremio_id}", c.kind).as_bytes())[..24]
                    ),
                    stremio_id,
                    title: name,
                    kind: c.kind.clone(),
                    id: c.id.clone(),
                    node: node.clone(),
                    extras,
                });
                if catalogs.len() >= 100 {
                    return catalogs;
                }
            }
        }
        catalogs
    }

    async fn fetch<T: DeserializeOwned>(
        &self,
        node: &Node,
        route: [&str; 3],
        extra: &Extras,
        refresh: bool,
    ) -> UpResult<T> {
        let url = endpoint(&node.url, route, extra)?;
        let net = &self.net;
        let bytes = self.data.try_get_with_by_ref(&url, async {
            net.small(
                net.client(node.allow_private).get(url.clone()),
                4 * 1024 * 1024,
            )
            .await
        });
        let bytes = if refresh {
            let fresh = net
                .small(
                    net.client(node.allow_private).get(url.clone()),
                    4 * 1024 * 1024,
                )
                .await?;
            self.data.insert(url.clone(), fresh.clone()).await;
            fresh
        } else {
            bytes.await.map_err(|err| *err)?
        };
        serde_json::from_slice(&bytes).map_err(|_| Upstream::Invalid)
    }

    pub async fn page(&self, catalog: &Catalog, extra: &Extras) -> UpResult<Vec<Meta>> {
        let Some(extra) = catalog.accept(extra) else {
            return Ok(Vec::new());
        };
        let reply: Metas = self
            .fetch(
                &catalog.node,
                ["catalog", &catalog.kind, &catalog.id],
                &extra,
                false,
            )
            .await?;
        Ok(reply
            .metas
            .unwrap_or_default()
            .into_iter()
            .take(200)
            .filter_map(|v| {
                let meta = serde_json::from_value::<Meta>(v)
                    .ok()?
                    .clean(&catalog.kind, catalog.node.local())?;
                Some(meta)
            })
            .collect())
    }

    pub async fn window(&self, catalog: &Catalog, extra: &Extras) -> UpResult<Vec<Meta>> {
        let mut metas = self.page(catalog, extra).await?;
        if !metas.is_empty() && catalog.extra("skip").is_some() {
            let mut params = extra.clone();
            params.push(("skip".into(), metas.len().to_string()));
            if let Ok(next) = self.page(catalog, &params).await {
                let mut ids: HashSet<String> = metas.iter().map(|m| m.id.clone()).collect();
                metas.extend(next.into_iter().filter(|m| ids.insert(m.id.clone())));
            }
        }
        Ok(metas)
    }

    pub async fn metadata(&self, kind: &str, id: &str) -> Option<Meta> {
        let nodes = self.manifests().await;
        let extra = Extras::new();
        let mut matches = stream::iter(
            nodes
                .into_iter()
                .filter(|(_, m)| m.supports("meta", kind, id)),
        )
        .map(|(node, _)| {
            let extra = &extra;
            async move {
                let reply: Metadata = self
                    .fetch(&node, ["meta", kind, id], extra, false)
                    .await
                    .ok()?;
                reply
                    .meta?
                    .clean(kind, node.local())
                    .filter(|meta| meta.id == id)
            }
        })
        .buffered(8);
        while let Some(meta) = matches.next().await {
            if meta.is_some() {
                return meta;
            }
        }
        None
    }

    pub async fn offers(&self, kind: &str, id: &str, refresh: bool) -> (Vec<Offer>, bool) {
        let extra = Extras::new();
        let nodes = self.manifests().await;
        let replies: Vec<_> = stream::iter(
            nodes
                .into_iter()
                .filter(|(_, m)| m.supports("stream", kind, id)),
        )
        .map(|(node, m)| {
            let extra = &extra;
            async move {
                let reply: UpResult<Streams> = self
                    .fetch(&node, ["stream", kind, id], extra, refresh)
                    .await;
                reply.map(|r| {
                    r.streams
                        .unwrap_or_default()
                        .into_iter()
                        .take(100)
                        .filter_map(|v| {
                            serde_json::from_value(v).ok().map(|raw| Offer {
                                source: visible(&m.name, 60),
                                raw,
                                node: Some(node.clone()),
                            })
                        })
                        .collect::<Vec<_>>()
                })
            }
        })
        .buffered(16)
        .collect()
        .await;
        let unavailable = !replies.is_empty() && replies.iter().all(Result::is_err);
        (
            replies
                .into_iter()
                .filter_map(Result::ok)
                .flatten()
                .take(1000)
                .collect(),
            unavailable,
        )
    }

    pub async fn subtitles(&self, kind: &str, id: &str) -> Vec<Track> {
        let extra = Extras::new();
        let nodes = self.manifests().await;
        stream::iter(
            nodes
                .into_iter()
                .filter(|(_, m)| m.supports("subtitles", kind, id)),
        )
        .map(|(node, _)| {
            let extra = &extra;
            async move {
                let r: UpResult<Subtitles> = self
                    .fetch(&node, ["subtitles", kind, id], extra, false)
                    .await;
                r.ok()
                    .and_then(|r| r.subtitles)
                    .unwrap_or_default()
                    .into_iter()
                    .take(24)
                    .filter_map(|v| make_track(serde_json::from_value(v).ok()?, node.local()))
                    .collect::<Vec<_>>()
            }
        })
        .buffered(12)
        .flat_map(stream::iter)
        .take(30)
        .collect()
        .await
    }
}

fn make_track(s: RawSubtitle, private: Option<&Url>) -> Option<Track> {
    Some(Track {
        lang: visible(&s.lang, 32),
        url: safe_http(&s.url, private)?,
        local_origin: private.cloned(),
    })
}

#[derive(Deserialize)]
struct Metas {
    metas: Option<Vec<Value>>,
}
#[derive(Deserialize)]
struct Metadata {
    meta: Option<Meta>,
}
#[derive(Deserialize)]
struct Streams {
    streams: Option<Vec<Value>>,
}
#[derive(Deserialize)]
struct Subtitles {
    subtitles: Option<Vec<Value>>,
}

fn endpoint(manifest: &Url, [resource, kind, id]: [&str; 3], extra: &Extras) -> UpResult<Url> {
    if !valid_id(id) {
        return Err(Upstream::Invalid);
    }
    let mut url = manifest.clone();
    url.set_query(None);
    url.path_segments_mut()
        .map_err(|_| Upstream::Invalid)?
        .pop()
        .extend([resource, kind, id]);
    let encoded = form_urlencoded::Serializer::new(String::new())
        .extend_pairs(extra)
        .finish()
        .replace('+', "%20");
    let suffix = if encoded.is_empty() {
        String::new()
    } else {
        format!("/{encoded}")
    };
    let mut url = Url::parse(&format!("{url}{suffix}.json")).map_err(|_| Upstream::Invalid)?;
    url.set_query(manifest.query());
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extra_keeps_delimiters_with_encoded_values() {
        let base = Url::parse("https://media.example.com/secret/manifest.json?auth=key").unwrap();
        let url = endpoint(
            &base,
            ["catalog", "movie", "top"],
            &vec![
                ("search".into(), "a&b / c".into()),
                ("skip".into(), "30".into()),
            ],
        )
        .unwrap();
        assert_eq!(
            url.as_str(),
            "https://media.example.com/secret/catalog/movie/top/search=a%26b%20%2F%20c&skip=30.json?auth=key"
        );
        assert!(endpoint(&base, ["catalog", "movie", ".."], &vec![]).is_err());
    }
}

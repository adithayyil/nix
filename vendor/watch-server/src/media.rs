use crate::{config::fingerprint, net::web_url};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use time::{
    Date, OffsetDateTime,
    format_description::well_known::{Iso8601, Rfc3339},
};
use url::Url;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Movie(String),
    Series(String),
    Episode { series: String, video: String },
    Season { series: String, number: u32 },
}

pub fn valid_id(s: &str) -> bool {
    (1..=180).contains(&s.len())
        && !matches!(s, "." | "..")
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.:".contains(&b))
}

impl Id {
    pub fn parse(s: &str) -> Option<Self> {
        let (ty, raw) = s.split_once('-')?;
        if raw.len() > 380 {
            return None;
        }
        Some(match ty {
            "m" if valid_id(raw) => Self::Movie(raw.into()),
            "s" if valid_id(raw) => Self::Series(raw.into()),
            "n" => {
                let (n, series) = raw.split_once('-')?;
                if !valid_id(series) {
                    return None;
                }
                Self::Season {
                    series: series.into(),
                    number: n.parse().ok()?,
                }
            }
            "e" => {
                let (len, tail) = raw.split_once('-')?;
                let len: usize = len.parse().ok()?;
                let (series, video) = tail.split_at_checked(len)?;
                if !valid_id(series) || !valid_id(video) {
                    return None;
                }
                Self::Episode {
                    series: series.into(),
                    video: video.into(),
                }
            }
            _ => return None,
        })
    }

    pub fn key(&self) -> String {
        match self {
            Self::Movie(id) => format!("m-{id}"),
            Self::Series(id) => format!("s-{id}"),
            Self::Episode { series, video } => format!("e-{}-{series}{video}", series.len()),
            Self::Season { series, number } => format!("n-{number}-{series}"),
        }
    }

    pub fn playable(&self) -> bool {
        matches!(self, Self::Movie(_) | Self::Episode { .. })
    }

    pub fn resource(&self) -> (&'static str, &str) {
        match self {
            Self::Movie(id) => ("movie", id),
            Self::Series(id)
            | Self::Episode { series: id, .. }
            | Self::Season { series: id, .. } => ("series", id),
        }
    }

    pub fn stream_resource(&self) -> (&'static str, &str) {
        if let Self::Episode { video, .. } = self {
            ("series", video)
        } else {
            self.resource()
        }
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Meta {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poster: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_info: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runtime: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub released: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub imdb_rating: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub genres: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cast: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub videos: Option<Vec<Video>>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Video {
    pub id: String,
    #[serde(alias = "name")]
    pub title: String,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    pub released: Option<String>,
    pub overview: Option<String>,
    pub thumbnail: Option<String>,
}

pub fn visible(raw: &str, max: usize) -> String {
    raw.chars()
        .filter(|&ch| !ch.is_control() || ch == '\n')
        .take(max)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn trim_option(s: &mut Option<String>, max: usize) {
    *s = s.take().map(|s| visible(&s, max)).filter(|s| !s.is_empty());
}

pub fn safe_http(raw: &str, private: Option<&Url>) -> Option<Url> {
    let url = Url::parse(raw).ok()?;
    (url.fragment().is_none() && web_url(&url, private.is_some_and(|p| p.origin() == url.origin())))
        .then_some(url)
}

impl Meta {
    pub fn clean(mut self, kind: &str, private: Option<&Url>) -> Option<Self> {
        if !valid_id(&self.id) || !(self.kind.is_empty() || self.kind == kind) {
            return None;
        }
        self.kind = kind.into();
        self.name = visible(&self.name, 220);
        if self.name.is_empty() {
            return None;
        }
        for url in [&mut self.poster, &mut self.background] {
            *url = url
                .take()
                .and_then(|raw| safe_http(&raw, private))
                .map(|url| url.to_string());
        }
        trim_option(&mut self.description, 3500);
        trim_option(&mut self.runtime, 40);
        trim_option(&mut self.release_info, 40);
        trim_option(&mut self.released, 40);
        for strings in [&mut self.genres, &mut self.cast].into_iter().flatten() {
            strings.truncate(24);
            for s in strings {
                *s = visible(s, 80);
            }
        }
        if let Some(videos) = &mut self.videos {
            videos.retain(|v| valid_id(&v.id) && v.episode.is_some() && v.season.is_some());
            videos.sort_by_key(|v| (v.season, v.episode));
            videos.dedup_by(|a, b| (a.season, a.episode) == (b.season, b.episode));
            videos.truncate(1500);
            for v in videos {
                v.title = visible(&v.title, 160);
                trim_option(&mut v.overview, 1200);
                trim_option(&mut v.released, 40);
                v.thumbnail = v
                    .thumbnail
                    .take()
                    .and_then(|url| safe_http(&url, private))
                    .map(|url| url.to_string());
            }
        }
        Some(self)
    }

    pub fn item(&self) -> Item {
        Item {
            id: if self.kind == "movie" {
                Id::Movie(self.id.clone()).key()
            } else {
                Id::Series(self.id.clone()).key()
            },
            kind: if self.kind == "movie" {
                "Movie"
            } else {
                "Series"
            },
            name: self.name.clone(),
            overview: self.description.clone(),
            production_year: self
                .year
                .as_ref()
                .and_then(int)
                .or_else(|| self.release_info.as_deref()?.get(..4)?.parse().ok()),
            genres: self.genres.clone().unwrap_or_default(),
            people: self
                .cast
                .iter()
                .flatten()
                .map(|name| json!({"Name": name, "Type": "Actor"}))
                .collect(),
            premiere_date: self.released.as_deref().and_then(date),
            run_time_ticks: self.runtime.as_deref().and_then(runtime),
            community_rating: self.imdb_rating.as_ref().and_then(rating),
            poster: self.poster.clone(),
            ..Item::default()
        }
    }

    pub fn episodes(&self) -> Vec<Item> {
        self.videos
            .iter()
            .flatten()
            .map(|v| Item {
                id: Id::Episode {
                    series: self.id.clone(),
                    video: v.id.clone(),
                }
                .key(),
                name: if v.title.is_empty() {
                    format!("Episode {}", v.episode.unwrap_or_default())
                } else {
                    v.title.clone()
                },
                kind: "Episode",
                series_id: Some(Id::Series(self.id.clone()).key()),
                series_name: Some(self.name.clone()),
                overview: v.overview.clone(),
                poster: v.thumbnail.clone().or_else(|| self.poster.clone()),
                parent_index_number: v.season,
                index_number: v.episode,
                premiere_date: v.released.as_deref().and_then(date),
                genres: self.genres.clone().unwrap_or_default(),
                run_time_ticks: self.runtime.as_deref().and_then(runtime),
                ..Item::default()
            })
            .collect()
    }

    pub fn seasons(&self) -> Vec<Item> {
        let mut seasons = BTreeMap::new();
        for video in self.videos.iter().flatten() {
            if let Some(n) = video.season {
                *seasons.entry(n).or_insert(0usize) += 1;
            }
        }
        seasons
            .into_iter()
            .map(|(n, count)| Item {
                id: Id::Season {
                    series: self.id.clone(),
                    number: n,
                }
                .key(),
                name: if n == 0 {
                    "Specials".into()
                } else {
                    format!("Season {n}")
                },
                kind: "Season",
                index_number: Some(n),
                child_count: Some(count),
                poster: self.poster.clone(),
                ..Item::default()
            })
            .collect()
    }
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct Item {
    pub id: String,
    pub name: String,
    #[serde(rename = "Type")]
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collection_type: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_index_number: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub index_number: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub child_count: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub playlist_item_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overview: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub premiere_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub production_year: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run_time_ticks: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub community_rating: Option<f32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub genres: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub people: Vec<Value>,
    #[serde(skip)]
    pub poster: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_tags: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_data: Option<UserData>,
}

impl Item {
    pub fn image_tag(&mut self) {
        self.image_tags = self
            .poster
            .as_ref()
            .map(|p| json!({"Primary": &fingerprint(p.as_bytes())[..16]}));
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct UserData {
    pub playback_position_ticks: u64,
    pub played: bool,
    pub is_favorite: bool,
    pub rating: Option<u8>,
    pub likes: Option<bool>,
    pub play_count: u32,
    pub last_played_date: Option<String>,
}

pub fn genre_id(s: &str) -> String {
    format!("g-{}", &fingerprint(s.to_lowercase().as_bytes())[..20])
}

pub fn int(v: &Value) -> Option<u32> {
    v.as_u64()
        .and_then(|v| v.try_into().ok())
        .or_else(|| v.as_str()?.parse().ok())
}
fn rating(v: &Value) -> Option<f32> {
    v.as_f64()
        .map(|n| n as f32)
        .or_else(|| v.as_str()?.parse().ok())
        .filter(|n| (0.0..=10.0).contains(n))
}

fn runtime(raw: &str) -> Option<u64> {
    let mut parts = raw.split_whitespace();
    let minutes = parts.next()?.parse::<u64>().ok()?;
    match parts.next().unwrap_or("min").to_ascii_lowercase().as_str() {
        "min" | "mins" | "minutes" => (1..=1500)
            .contains(&minutes)
            .then_some(minutes * 600_000_000),
        _ => None,
    }
}

pub fn date(s: &str) -> Option<String> {
    OffsetDateTime::parse(s, &Rfc3339)
        .or_else(|_| Date::parse(s, &Iso8601::DATE).map(|d| d.midnight().assume_utc()))
        .ok()?
        .format(&Rfc3339)
        .ok()
}

use anyhow::{Context, Result, bail, ensure};
use argon2::{Argon2, PasswordHash, PasswordHasher, password_hash::SaltString};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    env, fs,
    net::SocketAddr,
    path::{Path, PathBuf},
};
use url::Url;
use uuid::Uuid;
use zeroize::Zeroizing;

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub listen: SocketAddr,
    pub database: PathBuf,
    pub public_url: Url,
    pub cinemeta: bool,
    pub torbox_search: bool,
    pub upstream_timeout_seconds: u64,
    pub max_relay_streams: usize,
    pub trust_cloudflare: bool,
    pub users: Vec<User>,
    pub addons: Vec<AddonConfig>,
    pub streams: StreamRules,
    #[serde(skip)]
    pub torbox_key: Option<Zeroizing<String>>,
    #[serde(skip)]
    pub stremio_key: Option<[u8; 32]>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct User {
    pub name: String,
    pub password_hash: String,
    #[serde(default)]
    pub allow_downloads: bool,
}

impl User {
    pub fn id(&self) -> String {
        fingerprint(self.name.to_ascii_lowercase().as_bytes())
    }
    pub fn revision(&self) -> String {
        fingerprint(self.password_hash.as_bytes())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddonConfig {
    pub id: String,
    pub manifest: Option<Url>,
    pub manifest_env: Option<String>,
    #[serde(default)]
    pub allow_private: bool,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StreamRules {
    pub limit: usize,
    pub prefer_resolution: u32,
    pub max_resolution: Option<u32>,
    pub max_size_mib: Option<u64>,
    pub prefer: Vec<String>,
    pub exclude: Vec<String>,
}

impl Default for StreamRules {
    fn default() -> Self {
        Self {
            limit: 24,
            prefer_resolution: 1080,
            max_resolution: None,
            max_size_mib: None,
            prefer: vec!["web-dl".into(), "h264".into(), "avc".into()],
            exclude: Vec::new(),
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            listen: "127.0.0.1:8080".parse().unwrap(),
            database: "watch.sqlite3".into(),
            public_url: Url::parse("http://127.0.0.1:8080/").unwrap(),
            cinemeta: true,
            torbox_search: true,
            upstream_timeout_seconds: 7,
            max_relay_streams: 6,
            trust_cloudflare: false,
            users: Vec::new(),
            addons: Vec::new(),
            streams: StreamRules::default(),
            torbox_key: None,
            stremio_key: None,
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let raw = fs::read_to_string(path).context("could not read watch server config")?;
        let mut cfg: Config = toml::from_str(&raw).map_err(|err| {
            let line = err.span().map_or(1, |span| {
                raw.as_bytes()[..span.start.min(raw.len())]
                    .iter()
                    .filter(|&&b| b == b'\n')
                    .count()
                    + 1
            });
            anyhow::anyhow!("invalid watch config near line {line}")
        })?;
        if let Ok(listen) = env::var("WATCH_LISTEN") {
            cfg.listen = listen.parse().context("invalid WATCH_LISTEN")?;
        }
        if let Some(database) = env::var_os("WATCH_DATABASE") {
            ensure!(!database.is_empty(), "empty WATCH_DATABASE");
            cfg.database = database.into();
        }
        if let Ok(url) = env::var("WATCH_PUBLIC_URL") {
            cfg.public_url = url.parse().context("invalid WATCH_PUBLIC_URL")?;
        }
        if let Ok(trust) = env::var("WATCH_TRUST_CLOUDFLARE") {
            cfg.trust_cloudflare = trust.parse().context("invalid WATCH_TRUST_CLOUDFLARE")?;
        }
        if cfg.cinemeta {
            cfg.addons.push(AddonConfig {
                id: "cinemeta".into(),
                manifest: Some(Url::parse("https://v3-cinemeta.strem.io/manifest.json")?),
                manifest_env: None,
                allow_private: false,
            });
        }
        cfg.torbox_key = read_secret("WATCH_TORBOX_API_KEY")?;
        if let Some(key) = cfg.torbox_key.as_ref() {
            ensure!(
                key.len() >= 16 && key.len() <= 512 && key.bytes().all(|b| b.is_ascii_graphic()),
                "invalid TorBox API key"
            );
        }
        cfg.stremio_key = read_secret("WATCH_STREMIO_KEY")?.map(|key| {
            ensure!((32..=128).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'), "Stremio key must be URL-safe and at least 32 characters; run watch-server new-key");
            Ok::<_, anyhow::Error>(Sha256::digest(key.as_bytes()).into())
        }).transpose()?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&mut self) -> Result<()> {
        ensure!(
            !self.trust_cloudflare || self.listen.ip().is_loopback(),
            "trust_cloudflare requires a loopback listen address"
        );
        let p = &self.public_url;
        let loopback = match p.host() {
            Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
            Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
            Some(url::Host::Domain(host)) => host == "localhost",
            None => false,
        };
        ensure!(
            (p.scheme() == "https" || (p.scheme() == "http" && loopback))
                && p.has_host()
                && p.path() == "/"
                && p.query().is_none()
                && p.fragment().is_none()
                && p.username().is_empty()
                && p.password().is_none(),
            "public_url must be an HTTPS origin or loopback HTTP origin"
        );
        ensure!(
            (1..=64).contains(&self.users.len()),
            "configure at least one user (maximum 64)"
        );
        ensure!(
            (1..=12).contains(&self.upstream_timeout_seconds)
                && (1..=32).contains(&self.max_relay_streams),
            "invalid server timeout or relay limit"
        );
        ensure!(
            (1..=96).contains(&self.streams.limit) && self.addons.len() <= 16,
            "stream limit must be 1–96; at most 16 addons are allowed"
        );
        let mut seen = HashSet::new();
        for user in &self.users {
            ensure!(
                valid_slug(&user.name) && seen.insert(user.name.to_ascii_lowercase()),
                "user names must be unique and contain only letters, digits, '-' or '_'"
            );
            let Ok(phc) = PasswordHash::new(&user.password_hash) else {
                bail!("invalid password hash; use watch-server hash-password");
            };
            ensure!(
                phc.algorithm.as_str() == "argon2id" && phc.salt.is_some() && phc.hash.is_some(),
                "use Argon2id password hashes"
            );
        }
        seen.clear();
        for addon in &mut self.addons {
            ensure!(
                valid_slug(&addon.id) && !addon.id.contains("--") && seen.insert(addon.id.clone()),
                "invalid or duplicate addon id"
            );
            if let Some(key) = &addon.manifest_env {
                ensure!(
                    addon.manifest.is_none(),
                    "choose manifest or manifest_env, not both"
                );
                let raw = read_secret(key)?
                    .context("configured addon manifest environment variable is missing")?;
                addon.manifest = Some(
                    Url::parse(&raw).map_err(|_| anyhow::anyhow!("invalid addon manifest URL"))?,
                );
            }
            let url = addon
                .manifest
                .as_ref()
                .context("missing addon manifest URL")?;
            ensure!(
                url.path().ends_with("/manifest.json")
                    && url.fragment().is_none()
                    && crate::net::web_url(url, addon.allow_private),
                "invalid addon manifest URL; use HTTPS and /manifest.json"
            );
        }
        for terms in [&mut self.streams.exclude, &mut self.streams.prefer] {
            ensure!(
                terms.len() <= 32
                    && terms
                        .iter()
                        .all(|term| !term.trim().is_empty() && term.len() <= 120),
                "invalid stream rule terms"
            );
            for term in terms {
                *term = term.trim().to_lowercase();
            }
        }
        Ok(())
    }
}

fn read_secret(key: &str) -> Result<Option<Zeroizing<String>>> {
    let value = env::var(key).ok().filter(|v| !v.trim().is_empty());
    let path = env::var_os(format!("{key}_FILE")).filter(|p| !p.is_empty());
    let raw = match (value, path) {
        (Some(_), Some(_)) => bail!("set {key} or {key}_FILE, not both"),
        (Some(value), None) => Zeroizing::new(value),
        (None, Some(path)) => {
            Zeroizing::new(fs::read_to_string(path).context("could not read secret file")?)
        }
        (None, None) => return Ok(None),
    };
    let raw = raw.trim();
    ensure!(
        !raw.is_empty() && raw.len() <= 8192,
        "invalid secret length"
    );
    Ok(Some(Zeroizing::new(raw.to_owned())))
}

pub fn new_key() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

pub fn fingerprint(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn hash_password(password: &str) -> Result<String> {
    let salt = SaltString::encode_b64(Uuid::new_v4().as_bytes())
        .map_err(|_| anyhow::anyhow!("could not encode password salt"))?;
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|_| anyhow::anyhow!("could not hash password"))
}

fn valid_slug(s: &str) -> bool {
    (1..=48).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

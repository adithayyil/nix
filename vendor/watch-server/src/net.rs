use anyhow::Result;
use axum::http::{HeaderMap, StatusCode};
use bytes::{Bytes, BytesMut};
use futures_util::StreamExt;
use reqwest::{
    Client, Response,
    dns::{Name, Resolve, Resolving},
    redirect::Policy,
};
use serde::de::DeserializeOwned;
use std::{
    io,
    net::{IpAddr, Ipv4Addr},
    sync::Arc,
    time::Duration,
};
use tokio::sync::Semaphore;
use url::{Host, Url};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Upstream {
    Timeout,
    Failed,
    Invalid,
    Rejected(StatusCode),
}

pub type UpResult<T> = std::result::Result<T, Upstream>;

#[derive(Clone)]
pub struct Net {
    public: Client,
    private: Client,
    pub timeout: Duration,
    requests: Arc<Semaphore>,
}

impl Net {
    pub fn new(timeout: Duration) -> Result<Self> {
        let builder = || {
            Client::builder()
                .no_proxy()
                .redirect(Policy::none())
                .user_agent(concat!("watch-server/", env!("CARGO_PKG_VERSION")))
                .connect_timeout(Duration::from_secs(4))
                .read_timeout(Duration::from_secs(35))
        };
        Ok(Self {
            public: builder().dns_resolver(Arc::new(PublicDns)).build()?,
            private: builder().build()?,
            timeout,
            requests: Arc::new(Semaphore::new(32)),
        })
    }

    pub fn client(&self, private: bool) -> &Client {
        if private { &self.private } else { &self.public }
    }

    pub async fn json<T: DeserializeOwned>(&self, req: reqwest::RequestBuilder) -> UpResult<T> {
        let bytes = self.small(req, 4 * 1024 * 1024).await?;
        serde_json::from_slice(&bytes).map_err(|_| Upstream::Invalid)
    }

    pub async fn small(&self, req: reqwest::RequestBuilder, limit: usize) -> UpResult<Bytes> {
        let _permit = self.requests.try_acquire().map_err(|_| Upstream::Failed)?;
        let resp = req
            .timeout(self.timeout)
            .send()
            .await
            .map_err(request_error)?;
        bounded(resp, limit).await
    }

    pub async fn subtitle(&self, mut url: Url, private_origin: Option<&Url>) -> UpResult<Bytes> {
        let _permit = self.requests.try_acquire().map_err(|_| Upstream::Failed)?;
        for _ in 0..3 {
            let private = private_origin.is_some_and(|origin| origin.origin() == url.origin());
            if !web_url(&url, private) {
                return Err(Upstream::Invalid);
            }
            let resp = self
                .client(private)
                .get(url.clone())
                .timeout(self.timeout)
                .send()
                .await
                .map_err(request_error)?;
            if let Some(next) = follow(&url, &resp)? {
                url = next;
            } else {
                return bounded(resp, 2 * 1024 * 1024).await;
            }
        }
        Err(Upstream::Invalid)
    }
}

pub fn request_error(err: reqwest::Error) -> Upstream {
    if err.is_timeout() {
        Upstream::Timeout
    } else {
        Upstream::Failed
    }
}

pub fn web_url(url: &Url, private: bool) -> bool {
    if !(url.scheme() == "https" || (private && url.scheme() == "http"))
        || !url.username().is_empty()
        || url.password().is_some()
        || url.as_str().len() > 8192
    {
        return false;
    }
    match url.host() {
        Some(Host::Ipv4(ip)) => private || public_ip(ip.into()),
        Some(Host::Ipv6(ip)) => private || public_ip(ip.into()),
        Some(Host::Domain(d)) => {
            let d = d.trim_end_matches('.');
            private
                || (d.contains('.')
                    && ![
                        ".localhost",
                        ".local",
                        ".internal",
                        ".test",
                        ".invalid",
                        ".onion",
                    ]
                    .iter()
                    .any(|suffix| d.ends_with(suffix)))
        }
        None => false,
    }
}

pub fn follow(url: &Url, resp: &Response) -> UpResult<Option<Url>> {
    if !matches!(resp.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
        return Ok(None);
    }
    resp.headers()
        .get(axum::http::header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| url.join(v).ok())
        .map(Some)
        .ok_or(Upstream::Invalid)
}

async fn bounded(resp: Response, max: usize) -> UpResult<Bytes> {
    if !resp.status().is_success() {
        return Err(Upstream::Rejected(resp.status()));
    }
    if resp.content_length().is_some_and(|n| n > max as u64) {
        return Err(Upstream::Invalid);
    }
    let mut body = resp.bytes_stream();
    let mut output = BytesMut::new();
    while let Some(chunk) = body.next().await {
        let chunk = chunk.map_err(request_error)?;
        if chunk.len() > max - output.len() {
            return Err(Upstream::Invalid);
        }
        output.extend_from_slice(&chunk);
    }
    Ok(output.freeze())
}

pub fn allow_range(headers: &HeaderMap) -> bool {
    let mut ranges = headers.get_all(axum::http::header::RANGE).iter();
    let Some(value) = ranges.next() else {
        return true;
    };
    if ranges.next().is_some() {
        return false;
    }
    let Some((a, b)) = value
        .to_str()
        .ok()
        .and_then(|v| v.strip_prefix("bytes="))
        .and_then(|v| v.split_once('-'))
    else {
        return false;
    };
    match (a, b) {
        ("", "") => false,
        ("", n) => n.parse::<u64>().is_ok_and(|n| n > 0) && n.bytes().all(|b| b.is_ascii_digit()),
        (n, "") => n.parse::<u64>().is_ok() && n.bytes().all(|b| b.is_ascii_digit()),
        (a, b) => {
            a.parse::<u64>()
                .ok()
                .zip(b.parse::<u64>().ok())
                .is_some_and(|(a, b)| a <= b)
                && a.bytes().chain(b.bytes()).all(|b| b.is_ascii_digit())
        }
    }
}

struct PublicDns;
impl Resolve for PublicDns {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let ips: Vec<_> = tokio::net::lookup_host((name.as_str(), 0))
                .await?
                .filter(|addr| public_ip(addr.ip()))
                .collect();
            if ips.is_empty() {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "address is not public",
                )
                .into());
            }
            Ok(Box::new(ips.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

fn public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !ip.is_private()
                && !ip.is_loopback()
                && !ip.is_link_local()
                && !ip.is_documentation()
                && ip != Ipv4Addr::BROADCAST
                && a != 0
                && a < 224
                && !(a == 100 && (64..128).contains(&b))
                && !(a == 192 && b == 0 && [0, 2].contains(&c))
                && !(a == 198 && [18, 19].contains(&b))
        }
        IpAddr::V6(ip) => {
            if let Some(ip) = ip.to_ipv4_mapped() {
                return public_ip(ip.into());
            }
            let seg = ip.segments();
            seg[0] & 0xe000 == 0x2000
                && !(seg[0] == 0x2001 && (seg[1] < 0x0200 || seg[1] == 0x0db8))
                && seg[0] != 0x2002
                && seg[0] != 0x3fff
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_private_target_and_multiple_ranges() {
        for host in [
            "127.0.0.1",
            "[::ffff:10.0.0.2]",
            "[64:ff9b::a00:1]",
            "100.64.1.1",
            "169.254.169.254",
            "[fd00::1]",
            "localhost.",
        ] {
            assert!(
                !web_url(&Url::parse(&format!("https://{host}/x")).unwrap(), false),
                "{host}"
            );
        }
        let mut headers = HeaderMap::new();
        for (range, valid) in [
            ("bytes=0-99", true),
            ("bytes=500-", true),
            ("bytes=-100", true),
            ("bytes=0-1,3-4", false),
            ("bytes=-", false),
            ("bytes=50-1", false),
        ] {
            headers.insert(axum::http::header::RANGE, range.parse().unwrap());
            assert_eq!(allow_range(&headers), valid);
        }
    }
}

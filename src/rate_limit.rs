use std::{
    collections::HashMap,
    convert::Infallible,
    net::SocketAddr,
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::{
    extract::{ConnectInfo, FromRequestParts},
    http::{request::Parts, HeaderMap},
};
use hmac::{Hmac, Mac};
use rand::RngCore;
use sha2::Sha256;

use crate::AppState;

type HmacSha256 = Hmac<Sha256>;

struct Bucket {
    window_start: Instant,
    count: u32,
}

/// Small in-memory fixed-window limiter. Keys are HMACed before they reach the
/// map, so raw IP addresses never live in application memory for long.
pub struct RateLimiter {
    buckets: Mutex<HashMap<String, Bucket>>,
    key: [u8; 32],
    disabled: bool,
}

impl RateLimiter {
    pub fn new(disabled: bool) -> Self {
        let mut key = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut key);
        Self {
            buckets: Mutex::new(HashMap::new()),
            key,
            disabled,
        }
    }

    pub fn hash_key(&self, parts: &[&str]) -> String {
        let mut mac = HmacSha256::new_from_slice(&self.key).expect("hmac accepts any key length");
        for (index, part) in parts.iter().enumerate() {
            if index > 0 {
                mac.update(b"|");
            }
            mac.update(part.as_bytes());
        }
        hex::encode(&mac.finalize().into_bytes()[..16])
    }

    /// Returns `Err(retry_after_seconds)` when the bucket is exhausted.
    pub fn check(&self, key: String, limit: u32, window: Duration) -> Result<(), u64> {
        if self.disabled {
            return Ok(());
        }
        let now = Instant::now();
        let mut buckets = self
            .buckets
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if buckets.len() > 50_000 {
            buckets.retain(|_, bucket| {
                now.duration_since(bucket.window_start) < Duration::from_secs(3600)
            });
            if buckets.len() > 50_000 {
                buckets.clear();
            }
        }

        let bucket = buckets.entry(key).or_insert(Bucket {
            window_start: now,
            count: 0,
        });

        if now.duration_since(bucket.window_start) >= window {
            bucket.window_start = now;
            bucket.count = 0;
        }

        if bucket.count >= limit {
            let elapsed = now.duration_since(bucket.window_start).as_secs_f64();
            let remaining = (window.as_secs_f64() - elapsed).ceil().max(1.0) as u64;
            return Err(remaining);
        }

        bucket.count += 1;
        Ok(())
    }
}

/// Best-effort client address for rate limiting. Only ever used to derive an
/// ephemeral HMAC key; never persisted or logged.
#[derive(Clone, Debug)]
pub struct ClientIp(pub String);

impl FromRequestParts<AppState> for ClientIp {
    type Rejection = Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(ClientIp(resolve_client_ip(
            &parts.headers,
            &parts.extensions,
            state.config.trust_proxy,
        )))
    }
}

fn resolve_client_ip(
    headers: &HeaderMap,
    extensions: &axum::http::Extensions,
    trust_proxy: bool,
) -> String {
    if trust_proxy {
        if let Some(value) = header_first(headers, "cf-connecting-ip") {
            return value;
        }
        if let Some(value) = header_first(headers, "x-forwarded-for") {
            return value;
        }
        if let Some(value) = header_first(headers, "x-real-ip") {
            return value;
        }
    }
    extensions
        .get::<ConnectInfo<SocketAddr>>()
        .map(|info| info.0.ip().to_string())
        .unwrap_or_else(|| "local".to_string())
}

fn header_first(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

pub fn human_retry(seconds: u64) -> String {
    if seconds >= 3600 {
        let hours = seconds.div_ceil(3600);
        format!("{hours} hour{}", if hours == 1 { "" } else { "s" })
    } else if seconds >= 60 {
        let minutes = seconds.div_ceil(60);
        format!("{minutes} minute{}", if minutes == 1 { "" } else { "s" })
    } else {
        format!("{seconds} second{}", if seconds == 1 { "" } else { "s" })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limiter_enforces_limit_and_reports_retry() {
        let limiter = RateLimiter::new(false);
        let key = limiter.hash_key(&["ip", "1.2.3.4"]);
        assert!(limiter
            .check(key.clone(), 2, Duration::from_secs(60))
            .is_ok());
        assert!(limiter
            .check(key.clone(), 2, Duration::from_secs(60))
            .is_ok());
        let retry = limiter.check(key, 2, Duration::from_secs(60)).unwrap_err();
        assert!((1..=60).contains(&retry));
    }

    #[test]
    fn limiter_keys_are_stable_and_scoped() {
        let limiter = RateLimiter::new(false);
        let a = limiter.hash_key(&["ask", "1.1.1.1"]);
        let b = limiter.hash_key(&["ask", "1.1.1.1"]);
        let c = limiter.hash_key(&["ask", "2.2.2.2"]);
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn disabled_limiter_allows_everything() {
        let limiter = RateLimiter::new(true);
        for _ in 0..10 {
            assert!(limiter.check("k".into(), 1, Duration::from_secs(1)).is_ok());
        }
    }

    #[test]
    fn retry_formatting() {
        assert_eq!(human_retry(45), "45 seconds");
        assert_eq!(human_retry(61), "2 minutes");
        assert_eq!(human_retry(3600), "1 hour");
        assert_eq!(human_retry(7300), "3 hours");
    }
}

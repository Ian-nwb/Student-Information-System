use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use actix_web::HttpRequest;

use crate::error::{AppError, Result};

/// Counts requests per client within a fixed window. Kept in memory, which is
/// enough for the single server instance this runs as.
/// (bucket, client) to (requests in window, window start).
type Hits = HashMap<(&'static str, String), (u32, Instant)>;

#[derive(Default)]
pub struct Limiter {
    hits: Mutex<Hits>,
}

impl Limiter {
    pub fn check(
        &self,
        bucket: &'static str,
        client: String,
        max: u32,
        window: Duration,
    ) -> Result<()> {
        let now = Instant::now();
        let mut hits = self.hits.lock().unwrap_or_else(|e| e.into_inner());
        if hits.len() > 10_000 {
            hits.retain(|_, (_, start)| now.duration_since(*start) < Duration::from_secs(3600));
        }
        let entry = hits.entry((bucket, client)).or_insert((0, now));
        if now.duration_since(entry.1) >= window {
            *entry = (0, now);
        }
        entry.0 += 1;
        if entry.0 > max {
            return Err(AppError::TooManyRequests);
        }
        Ok(())
    }
}

/// The caller's address. Behind Render's proxy the last X-Forwarded-For entry
/// is the one the proxy added; earlier entries can be forged by the client.
pub fn client(req: &HttpRequest) -> String {
    req.headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.rsplit(',').next())
        .map(|ip| ip.trim().to_owned())
        .or_else(|| req.peer_addr().map(|a| a.ip().to_string()))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_after_the_limit_and_resets_after_the_window() {
        let limiter = Limiter::default();
        for _ in 0..3 {
            limiter
                .check("t", "a".into(), 3, Duration::from_millis(50))
                .unwrap();
        }
        assert!(
            limiter
                .check("t", "a".into(), 3, Duration::from_millis(50))
                .is_err()
        );
        limiter
            .check("t", "b".into(), 3, Duration::from_millis(50))
            .unwrap();
        std::thread::sleep(Duration::from_millis(60));
        limiter
            .check("t", "a".into(), 3, Duration::from_millis(50))
            .unwrap();
    }
}

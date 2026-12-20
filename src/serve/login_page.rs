//! Gateway login page rendering, constant-time key validation, and per-IP
//! brute-force protection.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::middleware::extract_client_ip;

const MAX_LOGIN_FAILURES_PER_MINUTE: usize = 5;
const MAX_BEARER_FAILURES_PER_MINUTE: usize = 20;
const AUTH_WINDOW: Duration = Duration::from_secs(60);

fn auth_fail_store() -> &'static Mutex<HashMap<String, Vec<Instant>>> {
    static STORE: OnceLock<Mutex<HashMap<String, Vec<Instant>>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(super) fn is_auth_rate_limited(bucket_key: &str, max_failures: usize) -> bool {
    let now = Instant::now();
    let mut map = auth_fail_store().lock().unwrap_or_else(|e| e.into_inner());
    let Some(hits) = map.get_mut(bucket_key) else {
        return false;
    };
    hits.retain(|t| now.duration_since(*t) < AUTH_WINDOW);
    hits.len() >= max_failures
}

pub(super) fn record_auth_failure(bucket_key: &str) {
    let now = Instant::now();
    let mut map = auth_fail_store().lock().unwrap_or_else(|e| e.into_inner());
    let hits = map.entry(bucket_key.to_string()).or_default();
    hits.retain(|t| now.duration_since(*t) < AUTH_WINDOW);
    hits.push(now);
    if map.len() > 2048 {
        map.retain(|_, v| {
            v.retain(|t| now.duration_since(*t) < AUTH_WINDOW);
            !v.is_empty()
        });
    }
}

pub(super) fn clear_auth_failures(bucket_key: &str) {
    let mut map = auth_fail_store().lock().unwrap_or_else(|e| e.into_inner());
    map.remove(bucket_key);
}

pub(super) fn is_bearer_rate_limited(client_ip: &str) -> bool {
    is_auth_rate_limited(
        &format!("bearer:{client_ip}"),
        MAX_BEARER_FAILURES_PER_MINUTE,
    )
}

pub(super) fn record_bearer_failure(client_ip: &str) {
    record_auth_failure(&format!("bearer:{client_ip}"));
}

pub(super) fn clear_bearer_failures(client_ip: &str) {
    clear_auth_failures(&format!("bearer:{client_ip}"));
}

/// Constant-time byte comparison to prevent timing side-channels on API keys.
pub(super) fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let len_diff = a.len() ^ b.len();
    let max_len = a.len().max(b.len());
    let mut diff = len_diff;
    for i in 0..max_len {
        let ba = a.get(i).copied().unwrap_or(0);
        let bb = b.get(i).copied().unwrap_or(0);
        diff |= (ba ^ bb) as usize;
    }
    diff == 0
}

pub(super) async fn handle_login(
    request: axum::http::Request<axum::body::Body>,
) -> axum::response::Response {
    let client_ip = extract_client_ip(request.headers());
    let bucket = format!("login:{client_ip}");

    if is_auth_rate_limited(&bucket, MAX_LOGIN_FAILURES_PER_MINUTE) {
        tracing::warn!("Rate-limited login attempts from IP {}", client_ip);
        return serve_login_page_with_status(
            Some("Too many failed sign-in attempts. Please wait 60 seconds and try again."),
            axum::http::StatusCode::TOO_MANY_REQUESTS,
            true,
        );
    }

    let body = match axum::body::to_bytes(request.into_body(), 4096).await {
        Ok(b) => b,
        Err(_) => {
            record_auth_failure(&bucket);
            return serve_login_page(Some("Invalid request"));
        }
    };
    let form = String::from_utf8_lossy(&body);
    let key = form
        .split('&')
        .find_map(|pair| {
            let mut kv = pair.splitn(2, '=');
            let k = kv.next()?;
            let v = kv.next()?;
            if k == "key" {
                Some(percent_decode(v))
            } else {
                None
            }
        })
        .unwrap_or_default();

    if is_valid_gateway_key(&key) {
        clear_auth_failures(&bucket);
        axum::http::Response::builder()
            .status(302)
            .header("location", "/")
            .header(
                "set-cookie",
                format!(
                    "pistachio_session={}; Path=/; Max-Age=604800; HttpOnly; Secure; SameSite=Strict",
                    key
                ),
            )
            .body(axum::body::Body::from(""))
            .unwrap()
    } else {
        record_auth_failure(&bucket);
        serve_login_page(Some("Invalid API key. Check your key and try again."))
    }
}

pub(super) fn serve_login_page(error: Option<&str>) -> axum::response::Response {
    serve_login_page_with_status(error, axum::http::StatusCode::UNAUTHORIZED, false)
}

fn serve_login_page_with_status(
    error: Option<&str>,
    status: axum::http::StatusCode,
    retry_after: bool,
) -> axum::response::Response {
    let instance = std::env::var("GATEWAY_INSTANCE").unwrap_or_else(|_| "gateway".to_string());
    let version = env!("CARGO_PKG_VERSION");
    let error_html = error
        .map(|e| {
            format!(
                r#"<div style="background:rgba(220,38,38,0.1);border:1px solid rgba(220,38,38,0.3);color:#fca5a5;padding:0.75rem 1rem;border-radius:3px;font-size:0.85rem;margin-bottom:1.5rem">{}</div>"#,
                e
            )
        })
        .unwrap_or_default();

    let html = format!(
        r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Pistachio - Sign In</title>
<link rel="icon" type="image/svg+xml" href="/favicon.svg">
<link rel="icon" type="image/png" href="/logos/pistachio-icon-128.png">
<link rel="preconnect" href="https://fonts.googleapis.com">
<link href="https://fonts.googleapis.com/css2?family=IBM+Plex+Mono:wght@400;500;600&family=IBM+Plex+Sans:wght@400;500;600;700&display=swap" rel="stylesheet">
<style>
*{{margin:0;padding:0;box-sizing:border-box}}
body{{background:#0b0d10;color:#d6d3d1;font-family:'IBM Plex Sans',sans-serif;min-height:100vh;display:flex;align-items:center;justify-content:center}}
.card{{width:100%;max-width:420px;padding:2.5rem;text-align:center;background:#12151b;border:1px solid #252c3a;border-radius:3px}}
.logo-mark{{width:56px;height:56px;border-radius:13px;display:block;margin:0 auto 1rem;box-shadow:0 0 22px rgba(52,211,153,0.28)}}
.instance{{font-family:'IBM Plex Mono',monospace;font-size:0.7rem;text-transform:uppercase;letter-spacing:0.15em;color:#7ec850;margin-bottom:1.75rem}}
h2{{font-size:1.1rem;font-weight:600;color:#fff;margin-bottom:0.5rem}}
.sub{{font-size:0.82rem;color:#98a2b3;margin-bottom:1.5rem;line-height:1.5}}
input{{width:100%;padding:0.8rem 1rem;background:#0b0d10;border:1px solid #323c4f;border-radius:3px;color:#fff;font-family:'IBM Plex Mono',monospace;font-size:0.88rem;outline:none;transition:border-color 0.2s}}
input:focus{{border-color:#7ec850}}
input::placeholder{{color:#667085}}
button{{width:100%;padding:0.8rem;margin-top:1rem;background:#7ec850;color:#0b0d10;border:none;border-radius:3px;font-size:0.9rem;font-weight:600;cursor:pointer;transition:filter 0.15s}}
button:hover{{filter:brightness(1.07)}}
.help{{margin-top:1.5rem;font-size:0.75rem;color:#667085;line-height:1.6}}
.help code{{background:#0b0d10;border:1px solid #252c3a;padding:0.15rem 0.4rem;border-radius:3px;font-family:'IBM Plex Mono',monospace;font-size:0.72rem;color:#cbd5e1}}
.footer{{margin-top:2rem;font-size:0.65rem;color:#475569}}
</style>
</head>
<body>
<div class="card">
<img src="/logos/pistachio-icon-128.png" alt="Pistachio" class="logo-mark" width="56" height="56">
<div class="instance">{instance}</div>
{error_html}
<h2>Pistachio Gateway</h2>
<p class="sub">Enter your API key to access this instance.</p>
<form method="POST" action="/auth/login">
<input type="password" name="key" placeholder="pst_..." autocomplete="off" autofocus required>
<button type="submit">Sign In</button>
</form>
<div class="help">
API clients: use <code>Authorization: Bearer pst_...</code><br>
Manage keys: <code>/admin/settings</code> after sign-in
</div>
<div class="footer">Pistachio v{version} &copy; 2026 DRM3 Labs Corp.</div>
</div>
</body>
</html>"##,
        instance = instance,
        error_html = error_html,
        version = version,
    );

    let mut builder = axum::http::Response::builder()
        .status(status)
        .header("content-type", "text/html; charset=utf-8")
        .header("cache-control", "no-store");
    if retry_after {
        builder = builder.header("retry-after", "60");
    }
    builder.body(axum::body::Body::from(html)).unwrap()
}

pub(super) fn is_valid_gateway_key(key: &str) -> bool {
    if key.is_empty() {
        return false;
    }
    if let Ok(env_key) = std::env::var("GATEWAY_API_KEY") {
        if !env_key.is_empty() && constant_time_eq(key.as_bytes(), env_key.as_bytes()) {
            return true;
        }
    }
    if let Ok(keys_json) = std::env::var("GATEWAY_API_KEYS") {
        if let Ok(serde_json::Value::Object(map)) =
            serde_json::from_str::<serde_json::Value>(&keys_json)
        {
            let mut matched = false;
            for candidate in map.keys() {
                if constant_time_eq(key.as_bytes(), candidate.as_bytes()) {
                    matched = true;
                }
            }
            if matched {
                return true;
            }
        }
    }
    if let Ok(ks) = crate::keystore::KeyStore::open() {
        // validate_key returns Ok(None) for an UNKNOWN key, and .is_ok() is
        // true for Ok(None) — so match the value, never just the Result.
        if matches!(ks.validate_key(key), Ok(Some(_))) {
            return true;
        }
    }
    false
}

fn percent_decode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.bytes();
    while let Some(b) = chars.next() {
        if b == b'%' {
            let hi = chars.next().and_then(|c| (c as char).to_digit(16));
            let lo = chars.next().and_then(|c| (c as char).to_digit(16));
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push((h * 16 + l) as u8 as char);
            }
        } else if b == b'+' {
            out.push(' ');
        } else {
            out.push(b as char);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_time_eq_handles_equal_and_unequal_lengths() {
        assert!(constant_time_eq(b"pst_abc123", b"pst_abc123"));
        assert!(!constant_time_eq(b"pst_abc123", b"pst_abc124"));
        assert!(!constant_time_eq(b"pst_abc", b"pst_abc123"));
        assert!(!constant_time_eq(b"", b"pst_abc"));
        assert!(constant_time_eq(b"", b""));
    }

    #[test]
    fn login_rate_limiter_blocks_after_five_failures_and_clears_on_success() {
        let bucket = "login:198.51.100.77";
        clear_auth_failures(bucket);
        for _ in 0..MAX_LOGIN_FAILURES_PER_MINUTE {
            assert!(!is_auth_rate_limited(bucket, MAX_LOGIN_FAILURES_PER_MINUTE));
            record_auth_failure(bucket);
        }
        assert!(
            is_auth_rate_limited(bucket, MAX_LOGIN_FAILURES_PER_MINUTE),
            "6th attempt must be rate-limited"
        );
        clear_auth_failures(bucket);
        assert!(!is_auth_rate_limited(bucket, MAX_LOGIN_FAILURES_PER_MINUTE));
    }
}

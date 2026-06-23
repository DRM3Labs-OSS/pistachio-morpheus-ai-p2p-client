//! Gateway login page rendering, key validation, and form decoding helpers.

pub(super) async fn handle_login(
    request: axum::http::Request<axum::body::Body>,
) -> axum::response::Response {
    let body = match axum::body::to_bytes(request.into_body(), 4096).await {
        Ok(b) => b,
        Err(_) => {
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
        serve_login_page(Some("Invalid API key. Check your key and try again."))
    }
}

pub(super) fn serve_login_page(error: Option<&str>) -> axum::response::Response {
    let instance = std::env::var("GATEWAY_INSTANCE").unwrap_or_else(|_| "gateway".to_string());
    let version = env!("CARGO_PKG_VERSION");
    let error_html = error
        .map(|e| {
            format!(
                r#"<div style="background:rgba(220,38,38,0.1);border:1px solid rgba(220,38,38,0.3);color:#fca5a5;padding:0.75rem 1rem;border-radius:8px;font-size:0.85rem;margin-bottom:1.5rem">{}</div>"#,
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
<link rel="icon" type="image/png" href="/logos/drm3-icon-black-white-consumer-128.png">
<link rel="preconnect" href="https://fonts.googleapis.com">
<link href="https://fonts.googleapis.com/css2?family=IBM+Plex+Mono:wght@400;500;600&family=IBM+Plex+Sans:wght@400;500;600;700&display=swap" rel="stylesheet">
<style>
*{{margin:0;padding:0;box-sizing:border-box}}
body{{background:#0c0a09;color:#d6d3d1;font-family:'IBM Plex Sans',sans-serif;min-height:100vh;display:flex;align-items:center;justify-content:center}}
.card{{width:100%;max-width:420px;padding:2.5rem;text-align:center}}
.logo{{font-size:2.5rem;font-weight:700;color:#fff;margin-bottom:0.25rem}}
.dots{{display:flex;gap:4px;justify-content:center;margin-bottom:1.5rem}}
.dots span{{width:8px;height:8px;border-radius:50%;background:#22c55e}}
.instance{{font-family:'IBM Plex Mono',monospace;font-size:0.7rem;text-transform:uppercase;letter-spacing:0.15em;color:#0891b2;margin-bottom:2rem}}
h2{{font-size:1.1rem;font-weight:600;color:#fff;margin-bottom:0.5rem}}
.sub{{font-size:0.82rem;color:#78716c;margin-bottom:1.5rem;line-height:1.5}}
input{{width:100%;padding:0.85rem 1rem;background:#1c1917;border:1px solid #44403c;border-radius:8px;color:#fff;font-family:'IBM Plex Mono',monospace;font-size:0.9rem;outline:none;transition:border-color 0.2s}}
input:focus{{border-color:#0891b2}}
input::placeholder{{color:#57534e}}
button{{width:100%;padding:0.85rem;margin-top:1rem;background:#0891b2;color:#fff;border:none;border-radius:8px;font-size:0.9rem;font-weight:600;cursor:pointer;transition:background 0.2s}}
button:hover{{background:#0e7490}}
.help{{margin-top:1.5rem;font-size:0.75rem;color:#57534e;line-height:1.6}}
.help code{{background:#1c1917;padding:0.15rem 0.4rem;border-radius:4px;font-family:'IBM Plex Mono',monospace;font-size:0.72rem}}
.footer{{margin-top:2rem;font-size:0.65rem;color:#44403c}}
</style>
</head>
<body>
<div class="card">
<div class="logo">3</div>
<div class="dots"><span></span><span></span><span></span></div>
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
Manage keys: <code>/admin/api-keys</code> after sign-in
</div>
<div class="footer">Pistachio v{version} &copy; 2026 DRM3 Labs Corp.</div>
</div>
</body>
</html>"##,
        instance = instance,
        error_html = error_html,
        version = version,
    );

    axum::http::Response::builder()
        .status(if error.is_some() { 401 } else { 401 })
        .header("content-type", "text/html; charset=utf-8")
        .header("cache-control", "no-store")
        .body(axum::body::Body::from(html))
        .unwrap()
}

pub(super) fn is_valid_gateway_key(key: &str) -> bool {
    if let Ok(env_key) = std::env::var("GATEWAY_API_KEY") {
        if key == env_key {
            return true;
        }
    }
    if let Ok(keys_json) = std::env::var("GATEWAY_API_KEYS") {
        if let Ok(keys) = serde_json::from_str::<serde_json::Value>(&keys_json) {
            if keys.get(key).is_some() {
                return true;
            }
        }
    }
    if let Ok(ks) = crate::keystore::KeyStore::open() {
        if ks.validate_key(key).is_ok() {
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

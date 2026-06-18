use super::login_page::{handle_login, is_valid_gateway_key, serve_login_page};

pub(crate) static ACTIVE_INFERENCE: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);
pub(crate) const MAX_CONCURRENT_INFERENCE: usize = 200;

pub(crate) async fn connection_limiter(
    request: axum::http::Request<axum::body::Body>,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let path = request.uri().path();

    let is_inference = path.starts_with("/inference/v1/");
    if !is_inference {
        return next.run(request).await;
    }

    let current = ACTIVE_INFERENCE.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    if current >= MAX_CONCURRENT_INFERENCE {
        ACTIVE_INFERENCE.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
        return axum::http::Response::builder()
            .status(429)
            .header("content-type", "application/json")
            .header("retry-after", "5")
            .body(axum::body::Body::from(
                r#"{"error":{"message":"Too many concurrent inference requests.","type":"rate_limit_error"}}"#,
            ))
            .unwrap();
    }

    let response = next.run(request).await;
    ACTIVE_INFERENCE.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    response
}

pub(crate) async fn gateway_auth_gate(
    request: axum::http::Request<axum::body::Body>,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let path = request.uri().path();
    let method = request.method().clone();

    if path == "/inference/health" || path == "/inference/ping" || path.starts_with("/.fly/") {
        return next.run(request).await;
    }

    if let Ok(allowed) = std::env::var("ALLOWED_HOSTS") {
        if !allowed.is_empty() {
            let allowed_list: Vec<String> = allowed
                .split(',')
                .map(|s| s.trim().to_lowercase())
                .collect();
            let host = request
                .headers()
                .get("host")
                .and_then(|h| h.to_str().ok())
                .unwrap_or("")
                .split(':')
                .next()
                .unwrap_or("")
                .to_lowercase();
            let is_localhost = host == "127.0.0.1" || host == "localhost" || host == "::1";
            if !host.is_empty() && !is_localhost && !allowed_list.iter().any(|a| a == &host) {
                return axum::http::Response::builder()
                    .status(421)
                    .body(axum::body::Body::from(""))
                    .unwrap();
            }
        }
    }

    if path == "/auth/login" && method == axum::http::Method::POST {
        return handle_login(request).await;
    }
    if path == "/auth/logout" {
        return axum::http::Response::builder()
            .status(302)
            .header("location", "/")
            .header(
                "set-cookie",
                "pistachio_session=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Strict",
            )
            .body(axum::body::Body::from(""))
            .unwrap();
    }

    if path == "/inference/api/sdk/status" {
        return next.run(request).await;
    }

    let auth_header = request
        .headers()
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");

    if auth_header.starts_with("Bearer ") && is_valid_gateway_key(&auth_header[7..]) {
        return next.run(request).await;
    }

    let cookies = request
        .headers()
        .get("cookie")
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
    let session_key = cookies
        .split(';')
        .filter_map(|c| {
            let mut parts = c.trim().splitn(2, '=');
            let name = parts.next()?;
            let val = parts.next()?;
            if name == "pistachio_session" {
                Some(val.to_string())
            } else {
                None
            }
        })
        .next();

    if let Some(ref key) = session_key {
        if is_valid_gateway_key(key) {
            return next.run(request).await;
        }
    }

    if path.starts_with("/assets/")
        || path.ends_with(".js")
        || path.ends_with(".css")
        || path.ends_with(".png")
        || path.ends_with(".ico")
        || path.ends_with(".woff2")
    {
        return next.run(request).await;
    }

    if path.starts_with("/inference/v1/")
        || path.starts_with("/admin/api/")
        || auth_header.starts_with("Bearer ")
    {
        return axum::http::Response::builder()
            .status(401)
            .header("content-type", "application/json")
            .body(axum::body::Body::from(
                r#"{"error":{"message":"Invalid API key","type":"authentication_error"}}"#,
            ))
            .unwrap();
    }

    serve_login_page(None)
}

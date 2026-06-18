use crate::error::{Error, Result};
use crate::morrpc::protocol::TcpContext;
use crate::tcp_log::{self, ErrorClass, ResponseType, TcpLogEntry};
use tokio::net::TcpStream;
use tokio::time::{timeout, Duration, Instant};

/// Connect to `addr` with a 10s timeout and enable TCP keepalive.
///
/// On failure, records the appropriate `TcpLogEntry` (mirroring the inline
/// logging the send/stream paths used) and returns the error. `timeout_msg`
/// supplies the path-specific connect-timeout message.
pub(super) async fn connect(
    addr: &str,
    endpoint: &str,
    method: &str,
    ctx: &TcpContext,
    t_start: Instant,
    t_connect_start: Instant,
    timeout_msg: &str,
) -> Result<TcpStream> {
    let stream = match timeout(Duration::from_secs(10), TcpStream::connect(addr)).await {
        Ok(Ok(s)) => s,
        Ok(Err(e)) => {
            let err_msg = format!("TCP connect failed to {}: {}", addr, e);
            tcp_log::record(TcpLogEntry {
                ts: tcp_log::now_ms(),
                method: method.to_string(),
                endpoint: endpoint.to_string(),
                session_id: ctx.session_id.clone(),
                bid_id: ctx.bid_id.clone(),
                model_id: ctx.model_id.clone(),
                connect_ms: t_connect_start.elapsed().as_millis() as u64,
                write_ms: 0,
                read_ms: 0,
                total_ms: t_start.elapsed().as_millis() as u64,
                request_bytes: 0,
                response_bytes: 0,
                request_head: None,
                response_head: None,
                ok: false,
                response_type: ResponseType::ConnectFailed,
                error: Some(err_msg.clone()),
                error_class: Some(ErrorClass::ConnectRefused),
            });
            return Err(Error::sdk("tcp_connect", err_msg));
        }
        Err(_) => {
            tcp_log::record(TcpLogEntry {
                ts: tcp_log::now_ms(),
                method: method.to_string(),
                endpoint: endpoint.to_string(),
                session_id: ctx.session_id.clone(),
                bid_id: ctx.bid_id.clone(),
                model_id: ctx.model_id.clone(),
                connect_ms: t_connect_start.elapsed().as_millis() as u64,
                write_ms: 0,
                read_ms: 0,
                total_ms: t_start.elapsed().as_millis() as u64,
                request_bytes: 0,
                response_bytes: 0,
                request_head: None,
                response_head: None,
                ok: false,
                response_type: ResponseType::Timeout,
                error: Some(timeout_msg.to_string()),
                error_class: Some(ErrorClass::ConnectTimeout),
            });
            return Err(Error::sdk("provider_timeout", timeout_msg.to_string()));
        }
    };

    let sock_ref = socket2::SockRef::from(&stream);
    let ka = socket2::TcpKeepalive::new().with_time(Duration::from_secs(10));
    let _ = sock_ref.set_tcp_keepalive(&ka);

    Ok(stream)
}

/// Skip leading whitespace/newlines in a byte buffer.
pub(super) fn trim_leading_whitespace(buf: &[u8]) -> &[u8] {
    let start = buf.iter().position(|&b| !b.is_ascii_whitespace());
    match start {
        Some(i) => &buf[i..],
        None => &[],
    }
}

/// Find the end position of the first complete JSON object in the buffer.
/// Returns 0 if no complete object found.
pub(super) fn find_json_end(buf: &[u8]) -> usize {
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escape = false;

    for (i, &b) in buf.iter().enumerate() {
        if escape {
            escape = false;
            continue;
        }
        if b == b'\\' && in_string {
            escape = true;
            continue;
        }
        if b == b'"' {
            in_string = !in_string;
            continue;
        }
        if in_string {
            continue;
        }
        if b == b'{' {
            depth += 1;
        } else if b == b'}' {
            depth -= 1;
            if depth == 0 {
                return i + 1;
            }
        }
    }
    0
}

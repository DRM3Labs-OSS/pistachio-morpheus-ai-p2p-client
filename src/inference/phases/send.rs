use crate::error::{Error, Result};
use crate::logs;
use crate::MorpheusClient;

/// Streaming TCP reads are the default transport; PISTACHIO_STREAM_READS=0
/// (or "false") reverts to the old buffered single-blob read.
fn stream_reads_enabled() -> bool {
    std::env::var("PISTACHIO_STREAM_READS")
        .map(|v| v != "0" && v.to_lowercase() != "false")
        .unwrap_or(true)
}

/// Ask the provider to stream (stream:true on the wire), then reassemble the
/// token chunks into one complete chat.completion JSON with the exact shape
/// the buffered path returns, so `phases::response::parse_response` and every
/// caller behind it see no difference. This is what removes the 120s ceiling:
/// the rolling per-chunk deadlines in `send_streaming` replace the old
/// whole-response timeout, so a 10-minute generation completes as long as
/// tokens keep flowing.
async fn prompt_streaming_aggregate(
    client: &MorpheusClient,
    provider_addr: &str,
    user_address: &str,
    session_id: &str,
    bid_id: &str,
    stake: &str,
    request_json: &serde_json::Value,
) -> Result<serde_json::Value> {
    use tokio::time::{timeout, Duration};

    let mut request = request_json.clone();
    if let Some(obj) = request.as_object_mut() {
        obj.insert("stream".to_string(), serde_json::Value::Bool(true));
    }

    let mut rx = client
        .provider_client
        .initiate_and_prompt_streaming(
            provider_addr,
            user_address,
            session_id,
            bid_id,
            stake,
            &request,
        )
        .await?;

    let mut content = String::new();
    let mut images: Vec<serde_json::Value> = Vec::new();
    let mut videos: Vec<serde_json::Value> = Vec::new();
    let mut reasoning_chars = 0usize;
    let mut finish_reason: Option<String> = None;
    let mut usage: Option<serde_json::Value> = None;
    let mut resp_id: Option<String> = None;
    let mut resp_model: Option<String> = None;
    let mut resp_created: Option<u64> = None;
    let mut chunks: u64 = 0;
    let mut truncated_by_error = false;

    // Overall safety ceiling. The per-chunk deadlines inside send_streaming do
    // the real work; this only stops a pathological infinite stream.
    let drain = timeout(Duration::from_secs(900), async {
        while let Some(item) = rx.recv().await {
            match item {
                Ok(chunk) => {
                    // A provider that ignored stream:true sends one complete
                    // response; likewise providerModelError payloads pass
                    // through untouched for the response phase to classify.
                    if chunk.get("providerModelError").is_some() {
                        return Some(chunk);
                    }
                    let choice0 = chunk.get("choices").and_then(|c| c.get(0));
                    if choice0.and_then(|c| c.get("message")).is_some() {
                        return Some(chunk);
                    }

                    chunks += 1;
                    if resp_id.is_none() {
                        resp_id = chunk
                            .get("id")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string());
                        resp_model = chunk
                            .get("model")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string());
                        resp_created = chunk.get("created").and_then(|v| v.as_u64());
                    }
                    if usage.is_none() {
                        if let Some(u) = chunk.get("usage") {
                            if u.is_object() {
                                usage = Some(u.clone());
                            }
                        }
                    }
                    if let Some(c0) = choice0 {
                        if let Some(fr) = c0.get("finish_reason").and_then(|v| v.as_str()) {
                            finish_reason = Some(fr.to_string());
                        }
                        if let Some(delta) = c0.get("delta") {
                            if let Some(t) = delta.get("content").and_then(|v| v.as_str()) {
                                content.push_str(t);
                            }
                            if let Some(arr) = delta.get("images").and_then(|v| v.as_array()) {
                                images.extend(arr.iter().cloned());
                            }
                            if let Some(arr) = delta.get("videos").and_then(|v| v.as_array()) {
                                videos.extend(arr.iter().cloned());
                            }
                            for k in ["thinking", "reasoning", "reasoning_content"] {
                                if let Some(t) = delta.get(k).and_then(|v| v.as_str()) {
                                    reasoning_chars += t.len();
                                }
                            }
                        }
                    }
                }
                Err(e) => {
                    if chunks == 0 || (content.is_empty() && images.is_empty() && videos.is_empty())
                    {
                        // Nothing usable arrived — let the caller fall back.
                        tracing::warn!("Streaming failed before any content: {}", e);
                        return Some(serde_json::Value::Null);
                    }
                    // Mid-stream death with partial content: surface what we
                    // have, marked truncated, instead of losing it all.
                    tracing::warn!(
                        "Stream died after {} chunks ({} chars), returning partial: {}",
                        chunks,
                        content.len(),
                        e
                    );
                    truncated_by_error = true;
                    break;
                }
            }
        }
        None
    })
    .await
    .map_err(|_| Error::sdk("provider_timeout", "Streaming exceeded 900s safety ceiling"))?;

    // A full single response (or passthrough error payload) short-circuits.
    if let Some(v) = drain {
        if v.is_null() {
            return Err(Error::sdk(
                "stream_empty",
                "Streaming produced no content before failing",
            ));
        }
        return Ok(v);
    }

    if chunks == 0 {
        return Err(Error::sdk(
            "stream_empty",
            "Provider closed the stream without sending any chunks",
        ));
    }

    let usage = usage.unwrap_or_else(|| {
        // Estimate when the provider's final chunk carried no usage object.
        let prompt_chars: usize = request_json
            .get("messages")
            .and_then(|m| m.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| m.get("content").and_then(|c| c.as_str()))
                    .map(|s| s.len())
                    .sum()
            })
            .unwrap_or(0);
        let completion_tokens = ((content.len() + reasoning_chars) / 4).max(1);
        let prompt_tokens = (prompt_chars / 4).max(1);
        serde_json::json!({
            "prompt_tokens": prompt_tokens,
            "completion_tokens": completion_tokens,
            "total_tokens": prompt_tokens + completion_tokens,
        })
    });

    let finish = if truncated_by_error {
        "length".to_string()
    } else {
        finish_reason.unwrap_or_else(|| "stop".to_string())
    };
    let created = resp_created.unwrap_or_else(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    });
    let model = resp_model.unwrap_or_else(|| {
        request_json
            .get("model")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string()
    });

    let mut msg = serde_json::json!({ "role": "assistant", "content": content });
    if !images.is_empty() {
        msg["images"] = serde_json::Value::Array(images);
    }
    if !videos.is_empty() {
        msg["videos"] = serde_json::Value::Array(videos);
    }

    Ok(serde_json::json!({
        "id": resp_id.unwrap_or_else(|| "chatcmpl-stream".to_string()),
        "object": "chat.completion",
        "created": created,
        "model": model,
        "choices": [{
            "index": 0,
            "message": msg,
            "finish_reason": finish,
        }],
        "usage": usage,
    }))
}

pub(crate) struct SendResult {
    pub response_json: serde_json::Value,
    pub provider_addr: String,
    pub bid_id: String,
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn send_to_provider(
    client: &MorpheusClient,
    session_id: &str,
    provider_addr: &str,
    bid_id: &str,
    stake: &str,
    model_name: &str,
    request_json: &serde_json::Value,
    trace_id: Option<&str>,
    direct: bool,
) -> Result<SendResult> {
    let (bid_id, provider_addr, actual_model_name) =
        resolve_bid(client, bid_id, provider_addr, model_name).await;

    let prompt_model_name =
        crate::inference::provider_quirks::fix_model_name(&actual_model_name, &provider_addr);
    let mut request_json = request_json.clone();
    if let Some(obj) = request_json.as_object_mut() {
        obj.insert(
            "model".to_string(),
            serde_json::Value::String(prompt_model_name),
        );
        obj.remove("session_id");
    }

    logs::info_with_data_and_trace(
        logs::LogCategory::Provider,
        "Connecting to provider".to_string(),
        serde_json::json!({
            "provider": &provider_addr[..provider_addr.len().min(20)],
            "model": &actual_model_name,
            "session": &session_id[..session_id.len().min(18)]
        }),
        trace_id.map(|s| s.to_string()),
    )
    .await;

    bridge_endpoint(client, &provider_addr, &bid_id).await;

    let user_address = client.wallet.address();

    // Streaming-first transport. The buffered read path waits for the whole
    // completion as one blob under a 120s cap, so any generation longer than
    // 120s (news analyses run 2-10k output tokens) times out even though the
    // provider is happily generating. Here we ask the provider to stream
    // (stream:true on the wire), consume token chunks with rolling deadlines,
    // and reassemble the full completion, so callers see the exact same
    // response shape as before. On any streaming failure we fall back to the
    // old buffered path, which also covers providers that reject stream:true.
    // Kill switch: PISTACHIO_STREAM_READS=0.
    if !direct && stream_reads_enabled() {
        match prompt_streaming_aggregate(
            client,
            &provider_addr,
            user_address,
            session_id,
            &bid_id,
            stake,
            &request_json,
        )
        .await
        {
            Ok(json) => {
                client.provider_client.record_success(&provider_addr).await;
                return Ok(SendResult {
                    response_json: json,
                    provider_addr,
                    bid_id,
                });
            }
            Err(e) => {
                tracing::warn!(
                    "Streaming transport failed ({}), falling back to buffered read",
                    e
                );
            }
        }
    }

    let response_json = if direct {
        client
            .provider_client
            .initiate_and_prompt_direct(
                &provider_addr,
                user_address,
                session_id,
                &bid_id,
                stake,
                &request_json,
            )
            .await
    } else {
        client
            .provider_client
            .initiate_and_prompt(
                &provider_addr,
                user_address,
                session_id,
                &bid_id,
                stake,
                &request_json,
            )
            .await
    };

    match response_json {
        Ok(json) => {
            client.provider_client.record_success(&provider_addr).await;
            Ok(SendResult {
                response_json: json,
                provider_addr,
                bid_id,
            })
        }
        Err(e) => {
            client.provider_client.record_failure(&provider_addr).await;
            handle_send_error(client, session_id, &provider_addr, &e).await;
            Err(e)
        }
    }
}

async fn resolve_bid(
    client: &MorpheusClient,
    bid_id: &str,
    provider_addr: &str,
    model_name: &str,
) -> (String, String, String) {
    if bid_id.starts_with("0x0000000000000000") || bid_id == "0x" {
        tracing::warn!(
            "Session has placeholder bid_id, looking up active bid for {}",
            model_name
        );
        let model_bid = client
            .contracts
            .find_provider_with_bid_for_model(model_name)
            .await
            .ok()
            .flatten();

        if let Some((
            found_provider_addr,
            found_bid_id,
            _endpoint,
            bid_model_name,
            _model_id,
            _price,
        )) = model_bid
        {
            let bid_hex = format!("0x{}", hex::encode(found_bid_id));
            let provider_hex = found_provider_addr.to_string().to_lowercase();
            tracing::info!(
                "Found active bid {} for model '{}' from provider {}",
                &bid_hex[..18],
                bid_model_name,
                &provider_hex[..12.min(provider_hex.len())]
            );
            (bid_hex, provider_hex, bid_model_name)
        } else {
            (
                bid_id.to_string(),
                provider_addr.to_string(),
                model_name.to_string(),
            )
        }
    } else {
        (
            bid_id.to_string(),
            provider_addr.to_string(),
            model_name.to_string(),
        )
    }
}

async fn bridge_endpoint(client: &MorpheusClient, provider_addr: &str, bid_id: &str) {
    if client
        .provider_client
        .get_endpoint(provider_addr)
        .await
        .is_none()
    {
        let data = client.marketplace.get().await;
        for provider in &data.providers {
            if provider.endpoint.is_empty() {
                continue;
            }
            for bid in &provider.bids {
                if bid.bid_id.to_lowercase() == bid_id.to_lowercase() {
                    tracing::info!(
                        "Bridging provider endpoint: chain {} → marketplace {} ({})",
                        &provider_addr[..provider_addr.len().min(12)],
                        &provider.address[..provider.address.len().min(12)],
                        &provider.endpoint,
                    );
                    client
                        .provider_client
                        .set_endpoint(provider_addr, &provider.endpoint)
                        .await;
                    return;
                }
            }
        }
    }
}

async fn handle_send_error(
    client: &MorpheusClient,
    session_id: &str,
    _provider_addr: &str,
    err: &crate::error::Error,
) {
    let err_msg = err.to_string();

    if err_msg.contains("session cannot be loaded") || err_msg.contains("session not found") {
        let is_local = {
            let pool = client.session_manager.pool().await;
            pool.sessions
                .values()
                .flatten()
                .find(|s| s.id == session_id)
                .map(|s| s.source == crate::session::SessionSource::Local)
                .unwrap_or(false)
        };
        if is_local {
            tracing::info!(
                "Local session {} rejected by provider (still syncing?)",
                &session_id[..12.min(session_id.len())],
            );
        } else {
            tracing::warn!(
                "Blacklisting stale chain session {} (provider rejected)",
                &session_id[..12.min(session_id.len())],
            );
            let mut pool = client.session_manager.pool_mut().await;
            pool.add_to_blacklist(session_id);
            pool.remove_session(session_id);
        }
    }

    if err_msg.contains("invalid signature") {
        tracing::warn!(
            "Clearing init cache for session {} (invalid signature — re-init needed)",
            &session_id[..12.min(session_id.len())]
        );
        client.provider_client.clear_session_init(session_id).await;
    }
}

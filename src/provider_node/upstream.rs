//! OpenAI-compatible HTTP upstream proxy for Morpheus `session.prompt`.
//!
//! Forwards decrypted chat-completion payloads to any OpenAI-compatible `/v1`
//! endpoint (OpenAI, OpenRouter, Together, Fireworks, Groq, Ollama, vLLM, etc.),
//! rewrites the `model` field according to the provider's route table, and
//! streams ECIES-encrypted JSON-RPC frames back over the MOR-RPC TCP socket.

use std::time::{Duration, Instant};

use futures::StreamExt;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, AUTHORIZATION, CONTENT_TYPE};
use serde_json::{json, Value};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

use crate::error::{Error, Result};
use crate::morrpc::MorRpc;

use super::config::UpstreamConfig;
use super::sessions::PromptMetrics;

/// Reusable HTTP client configured for the upstream OpenAI-compatible API.
pub struct UpstreamProxy {
    http: reqwest::Client,
    completions_url: String,
    models_url: String,
    default_headers: HeaderMap,
}

impl UpstreamProxy {
    pub fn new(cfg: &UpstreamConfig) -> Result<Self> {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        if let Some(ref key) = cfg.api_key {
            if !key.trim().is_empty() {
                let hv = HeaderValue::from_str(&format!("Bearer {}", key.trim())).map_err(|e| {
                    Error::config(format!("Invalid upstream API key header: {}", e))
                })?;
                headers.insert(AUTHORIZATION, hv);
            }
        }
        for (k, v) in &cfg.extra_headers {
            let name = HeaderName::from_bytes(k.as_bytes()).map_err(|e| {
                Error::config(format!("Invalid upstream header name '{}': {}", k, e))
            })?;
            let val = HeaderValue::from_str(v).map_err(|e| {
                Error::config(format!("Invalid upstream header value for '{}': {}", k, e))
            })?;
            headers.insert(name, val);
        }

        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(cfg.timeout_secs.max(10)))
            .build()
            .map_err(|e| Error::config(format!("Failed to build upstream HTTP client: {}", e)))?;

        let base = cfg.base_url.trim_end_matches('/');
        let completions_url = if base.ends_with("/chat/completions") {
            base.to_string()
        } else {
            format!("{}/chat/completions", base)
        };
        let models_url = if let Some(prefix) = base.strip_suffix("/chat/completions") {
            format!("{}/models", prefix)
        } else {
            format!("{}/models", base)
        };

        Ok(Self {
            http,
            completions_url,
            models_url,
            default_headers: headers,
        })
    }

    /// Lightweight upstream connectivity check (`GET /models`, 6s timeout).
    pub async fn probe_health(&self) -> Result<u16> {
        let resp = self
            .http
            .get(&self.models_url)
            .headers(self.default_headers.clone())
            .timeout(Duration::from_secs(6))
            .send()
            .await
            .map_err(|e| Error::sdk("upstream_probe", format!("Upstream unreachable: {}", e)))?;
        Ok(resp.status().as_u16())
    }

    /// Forward an OpenAI chat-completions request, rewrite `model` to
    /// `upstream_model`, and write ECIES-encrypted MOR-RPC response frames to
    /// `socket`. Returns per-prompt metrics for `session.report`.
    pub async fn forward_prompt(
        &self,
        request_id: &str,
        mut prompt_body: Value,
        upstream_model: &str,
        client_pubkey: &str,
        provider_rpc: &MorRpc,
        socket: &mut TcpStream,
    ) -> Result<PromptMetrics> {
        let is_stream = prompt_body
            .get("stream")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        if let Some(obj) = prompt_body.as_object_mut() {
            obj.insert(
                "model".to_string(),
                Value::String(upstream_model.to_string()),
            );
        }

        let t_start = Instant::now();
        let response = self
            .http
            .post(&self.completions_url)
            .headers(self.default_headers.clone())
            .json(&prompt_body)
            .send()
            .await
            .map_err(|e| Error::sdk("upstream_http", format!("Upstream request failed: {}", e)))?;

        let status = response.status();
        if !status.is_success() {
            let err_body = response.text().await.unwrap_or_default();
            let snippet: String = err_body.chars().take(300).collect();
            return Err(Error::sdk(
                "upstream_error",
                format!("Upstream returned HTTP {}: {}", status.as_u16(), snippet),
            ));
        }

        if is_stream {
            self.stream_sse_response(
                request_id,
                response,
                client_pubkey,
                provider_rpc,
                socket,
                t_start,
            )
            .await
        } else {
            self.send_buffered_response(
                request_id,
                response,
                client_pubkey,
                provider_rpc,
                socket,
                t_start,
            )
            .await
        }
    }

    async fn send_buffered_response(
        &self,
        request_id: &str,
        response: reqwest::Response,
        client_pubkey: &str,
        provider_rpc: &MorRpc,
        socket: &mut TcpStream,
        t_start: Instant,
    ) -> Result<PromptMetrics> {
        let body_text = response.text().await.map_err(|e| {
            Error::sdk(
                "upstream_read",
                format!("Failed reading upstream body: {}", e),
            )
        })?;
        let elapsed_ms = t_start.elapsed().as_millis() as u64;

        let (input_tokens, output_tokens) = extract_usage_from_str(&body_text);
        let tps_scaled_1000 = compute_tps_scaled_1000(output_tokens, elapsed_ms);

        write_encrypted_frame(socket, request_id, &body_text, client_pubkey, provider_rpc).await?;

        Ok(PromptMetrics {
            input_tokens,
            output_tokens,
            ttft_ms: elapsed_ms.min(u32::MAX as u64) as u32,
            tps_scaled_1000,
        })
    }

    async fn stream_sse_response(
        &self,
        request_id: &str,
        response: reqwest::Response,
        client_pubkey: &str,
        provider_rpc: &MorRpc,
        socket: &mut TcpStream,
        t_start: Instant,
    ) -> Result<PromptMetrics> {
        let mut byte_stream = response.bytes_stream();
        // Buffer raw bytes until `\n` so multi-byte UTF-8 codepoints (emoji, CJK,
        // em-dashes) split across HTTP chunks are never corrupted to U+FFFD.
        let mut raw_buf: Vec<u8> = Vec::with_capacity(4096);
        let mut ttft_ms: Option<u32> = None;
        let mut input_tokens: u32 = 0;
        let mut output_tokens: u32 = 0;
        let mut chunk_tokens_est: u32 = 0;
        let mut sent_done = false;

        while let Some(chunk_res) = byte_stream.next().await {
            let chunk = chunk_res.map_err(|e| {
                Error::sdk("upstream_stream", format!("Upstream stream error: {}", e))
            })?;
            raw_buf.extend_from_slice(&chunk);

            while let Some(nl_pos) = raw_buf.iter().position(|&b| b == b'\n') {
                let line_bytes: Vec<u8> = raw_buf.drain(..=nl_pos).collect();
                let raw_line = String::from_utf8_lossy(&line_bytes).trim().to_string();
                if process_sse_line(
                    &raw_line,
                    request_id,
                    client_pubkey,
                    provider_rpc,
                    socket,
                    t_start,
                    &mut ttft_ms,
                    &mut input_tokens,
                    &mut output_tokens,
                    &mut chunk_tokens_est,
                )
                .await?
                {
                    sent_done = true;
                    break;
                }
            }
            if sent_done {
                break;
            }
        }

        // Flush any trailing line that lacked a final `\n` before EOF.
        if !sent_done && !raw_buf.is_empty() {
            let raw_line = String::from_utf8_lossy(&raw_buf).trim().to_string();
            if process_sse_line(
                &raw_line,
                request_id,
                client_pubkey,
                provider_rpc,
                socket,
                t_start,
                &mut ttft_ms,
                &mut input_tokens,
                &mut output_tokens,
                &mut chunk_tokens_est,
            )
            .await?
            {
                sent_done = true;
            }
        }

        if !sent_done {
            write_encrypted_frame(socket, request_id, "[DONE]", client_pubkey, provider_rpc)
                .await?;
        }

        let final_out = if output_tokens > 0 {
            output_tokens
        } else {
            chunk_tokens_est
        };
        let total_ms = t_start.elapsed().as_millis() as u64;
        Ok(PromptMetrics {
            input_tokens,
            output_tokens: final_out,
            ttft_ms: ttft_ms.unwrap_or_else(|| total_ms.min(u32::MAX as u64) as u32),
            tps_scaled_1000: compute_tps_scaled_1000(final_out, total_ms),
        })
    }
}

/// Process a single trimmed SSE line; returns `Ok(true)` when `[DONE]` was sent.
#[allow(clippy::too_many_arguments)]
async fn process_sse_line(
    raw_line: &str,
    request_id: &str,
    client_pubkey: &str,
    provider_rpc: &MorRpc,
    socket: &mut TcpStream,
    t_start: Instant,
    ttft_ms: &mut Option<u32>,
    input_tokens: &mut u32,
    output_tokens: &mut u32,
    chunk_tokens_est: &mut u32,
) -> Result<bool> {
    if raw_line.is_empty() || raw_line.starts_with(':') {
        return Ok(false);
    }
    let Some(data) = raw_line.strip_prefix("data:").map(|s| s.trim()) else {
        return Ok(false);
    };
    if data.is_empty() {
        return Ok(false);
    }

    if data == "[DONE]" {
        write_encrypted_frame(socket, request_id, "[DONE]", client_pubkey, provider_rpc).await?;
        return Ok(true);
    }

    if ttft_ms.is_none() {
        *ttft_ms = Some(t_start.elapsed().as_millis().min(u32::MAX as u128) as u32);
    }
    *chunk_tokens_est = chunk_tokens_est.saturating_add(1);

    let (u_in, u_out) = extract_usage_from_str(data);
    if u_in > 0 {
        *input_tokens = u_in;
    }
    if u_out > 0 {
        *output_tokens = u_out;
    }

    write_encrypted_frame(socket, request_id, data, client_pubkey, provider_rpc).await?;
    Ok(false)
}

async fn write_encrypted_frame(
    socket: &mut TcpStream,
    request_id: &str,
    plaintext: &str,
    client_pubkey: &str,
    provider_rpc: &MorRpc,
) -> Result<()> {
    let encrypted = provider_rpc.encrypt(plaintext.as_bytes(), client_pubkey)?;
    let frame = json!({
        "id": request_id,
        "result": { "message": encrypted }
    });
    let mut line = serde_json::to_vec(&frame)?;
    line.push(b'\n');
    socket
        .write_all(&line)
        .await
        .map_err(|e| Error::sdk("tcp_write", format!("Client socket write failed: {}", e)))?;
    socket
        .flush()
        .await
        .map_err(|e| Error::sdk("tcp_flush", format!("Client socket flush failed: {}", e)))?;
    Ok(())
}

fn extract_usage_from_str(json_str: &str) -> (u32, u32) {
    let Ok(val) = serde_json::from_str::<Value>(json_str) else {
        return (0, 0);
    };
    let Some(usage) = val.get("usage") else {
        return (0, 0);
    };
    let prompt_tokens = usage
        .get("prompt_tokens")
        .and_then(|v| v.as_u64())
        .unwrap_or(0)
        .min(u32::MAX as u64) as u32;
    let completion_tokens = usage
        .get("completion_tokens")
        .and_then(|v| v.as_u64())
        .unwrap_or(0)
        .min(u32::MAX as u64) as u32;
    (prompt_tokens, completion_tokens)
}

fn compute_tps_scaled_1000(output_tokens: u32, elapsed_ms: u64) -> u32 {
    if output_tokens == 0 || elapsed_ms == 0 {
        return 0;
    }
    let scaled = ((output_tokens as u128) * 1_000_000) / (elapsed_ms as u128);
    scaled.min(u32::MAX as u128) as u32
}

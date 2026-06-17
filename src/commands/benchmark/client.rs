use std::time::{Duration, Instant};

use super::types::{
    ChatRequest, ChatResponse, ChatResult, ClaimResponse, Message, ModelsResponse,
};

pub(super) fn build_client(api_key: &str) -> reqwest::Client {
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert(
        reqwest::header::AUTHORIZATION,
        format!("Bearer {}", api_key).parse().unwrap(),
    );
    headers.insert(
        reqwest::header::CONTENT_TYPE,
        "application/json".parse().unwrap(),
    );
    reqwest::Client::builder()
        .default_headers(headers)
        .build()
        .unwrap()
}

pub(super) async fn get_models(
    client: &reqwest::Client,
    url: &str,
    explicit: Option<&str>,
    max: usize,
) -> anyhow::Result<Vec<(String, u32)>> {
    if let Some(list) = explicit {
        return Ok(list
            .split(',')
            .map(|s| (s.trim().to_string(), 0u32))
            .collect());
    }
    let resp = client
        .get(format!("{}/inference/v1/models", url))
        .send()
        .await?;
    if !resp.status().is_success() {
        anyhow::bail!("Models fetch failed: {}", resp.status());
    }
    let data: ModelsResponse = resp.json().await?;
    let models: Vec<(String, u32)> = data
        .data
        .unwrap_or_default()
        .into_iter()
        .filter(|m| m.lanes_available.or(m.sessions).or(m.lanes).unwrap_or(0) > 0)
        .map(|m| {
            let avail = m.lanes_available.or(m.sessions).or(m.lanes).unwrap_or(0);
            (m.id, avail)
        })
        .take(max)
        .collect();
    Ok(models)
}

pub(super) async fn claim_lane(
    client: &reqwest::Client,
    url: &str,
    model: &str,
) -> anyhow::Result<(String, String, String)> {
    let resp = client
        .post(format!("{}/inference/v1/sessions/claim", url))
        .json(&serde_json::json!({ "model": model, "idle_timeout_secs": 600 }))
        .send()
        .await?;
    let data: ClaimResponse = resp.json().await?;
    if let Some(err) = data.error {
        anyhow::bail!("Claim {}: {}", model, data.message.unwrap_or(err));
    }
    Ok((
        data.claim_id.unwrap_or_default(),
        data.session_id.unwrap_or_default(),
        data.provider.unwrap_or_default(),
    ))
}

pub(super) async fn release_claim(client: &reqwest::Client, url: &str, claim_id: &str) {
    let _ = client
        .post(format!("{}/inference/v1/sessions/release", url))
        .json(&serde_json::json!({ "claim_id": claim_id }))
        .send()
        .await;
}

pub(super) fn extract_error_message(status: u16, body: &str) -> String {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(msg) = v
            .get("error")
            .and_then(|e| e.get("message"))
            .and_then(|m| m.as_str())
        {
            let code = v
                .get("error")
                .and_then(|e| e.get("code"))
                .and_then(|c| c.as_str())
                .unwrap_or("unknown");
            return format!("{} {} — {}", status, code, msg);
        }
        if let Some(msg) = v.get("error").and_then(|e| e.as_str()) {
            return format!("{} — {}", status, msg);
        }
        if let Some(pi) = v.get("_pistachio") {
            let model = pi.get("model").and_then(|m| m.as_str()).unwrap_or("");
            let code = v
                .get("error")
                .and_then(|e| e.get("code"))
                .and_then(|c| c.as_str())
                .unwrap_or("");
            let msg = v
                .get("error")
                .and_then(|e| e.get("message"))
                .and_then(|m| m.as_str())
                .unwrap_or("provider error");
            return format!("{} on {} — {} {}", status, model, code, msg);
        }
    }
    if status == 429 {
        return format!("429 rate limited — lane busy (prior request still pending)");
    }
    format!("{} — {}", status, &body[..body.len().min(120)])
}

pub(super) async fn send_chat(
    client: &reqwest::Client,
    url: &str,
    model: &str,
    session_id: &str,
    prompt: &str,
    max_tokens: u32,
    timeout: Duration,
) -> ChatResult {
    let start = Instant::now();
    let body = ChatRequest {
        model,
        messages: vec![Message {
            role: "user",
            content: prompt,
        }],
        session_id,
        max_tokens,
        temperature: 0.3,
    };
    let result = client
        .post(format!("{}/inference/v1/chat/completions", url))
        .json(&body)
        .timeout(timeout)
        .send()
        .await;
    let latency = start.elapsed().as_millis() as u64;
    match result {
        Ok(resp) => {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            if !status.is_success() {
                let error = extract_error_message(status.as_u16(), &text);
                return ChatResult::Err { latency, error };
            }
            match serde_json::from_str::<ChatResponse>(&text) {
                Ok(data) => {
                    let pt = data
                        .usage
                        .as_ref()
                        .and_then(|u| u.prompt_tokens)
                        .unwrap_or(0);
                    let ct = data
                        .usage
                        .as_ref()
                        .and_then(|u| u.completion_tokens)
                        .unwrap_or(0);
                    let content = data
                        .choices
                        .and_then(|c| c.into_iter().next())
                        .and_then(|c| c.message)
                        .and_then(|m| m.content)
                        .unwrap_or_default();
                    ChatResult::Ok {
                        latency,
                        prompt_tokens: pt,
                        completion_tokens: ct,
                        content,
                    }
                }
                Err(e) => ChatResult::Err {
                    latency,
                    error: format!("Response parse error: {}", e),
                },
            }
        }
        Err(e) => {
            let error = if e.is_timeout() {
                format!("Timeout after {}ms — provider did not respond", latency)
            } else if e.is_connect() {
                format!("Connection failed — could not reach provider")
            } else {
                let msg = e.to_string();
                if msg.contains("error sending request") {
                    format!("Timeout after {}ms — provider did not respond", latency)
                } else {
                    format!("Request failed — {}", msg)
                }
            };
            ChatResult::Err { latency, error }
        }
    }
}

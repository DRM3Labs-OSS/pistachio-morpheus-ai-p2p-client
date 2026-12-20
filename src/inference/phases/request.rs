use crate::error::Result;
use crate::inference::types::*;

const MAX_CONVERSATION_BYTES: usize = 32_000;
pub(crate) const MAX_CONVERSATION_BYTES_HALF: usize = MAX_CONVERSATION_BYTES / 2;

pub(crate) struct BuiltRequest {
    pub json: serde_json::Value,
    pub original_max_tokens: i64,
    pub full_json_len: usize,
}

pub(crate) fn build_request_json(request: &mut ChatRequest) -> Result<BuiltRequest> {
    let full_json = serde_json::to_string(&request.messages).unwrap_or_default();
    let full_json_len = full_json.len();

    if full_json.len() > MAX_CONVERSATION_BYTES && request.messages.len() > 2 {
        trim_context(request, &full_json);
    }

    let original_max_tokens = request.max_tokens.unwrap_or(4096) as i64;
    if request.max_tokens == Some(32768) {
        request.max_tokens = None;
    }

    let mut json = serde_json::json!({
        "model": request.model,
        "messages": request.messages,
    });
    if let Some(t) = request.temperature {
        json["temperature"] = serde_json::json!(t);
    }
    if let Some(t) = request.max_tokens {
        json["max_tokens"] = serde_json::json!(t);
    }
    if let Some(t) = request.top_p {
        json["top_p"] = serde_json::json!(t);
    }
    if let Some(true) = request.stream {
        json["stream"] = serde_json::json!(true);
    }
    if let Some(ref s) = request.stop {
        if !s.is_empty() {
            json["stop"] = serde_json::json!(s);
        }
    }
    if let Some(ref m) = request.modalities {
        if !m.is_empty() {
            json["modalities"] = serde_json::json!(m);
        }
    }
    if let Some(ref ic) = request.image_config {
        json["image_config"] = ic.clone();
    }

    Ok(BuiltRequest {
        json,
        original_max_tokens,
        full_json_len,
    })
}

fn trim_context(request: &mut ChatRequest, full_json: &str) {
    let system_msg = if request
        .messages
        .first()
        .map(|m| m.role == MessageRole::System)
        .unwrap_or(false)
    {
        Some(request.messages[0].clone())
    } else {
        None
    };
    let non_system: Vec<_> = request
        .messages
        .iter()
        .filter(|m| m.role != MessageRole::System)
        .cloned()
        .collect();

    let mut keep_from = 0;
    for i in 0..non_system.len() {
        let mut candidate: Vec<Message> = Vec::new();
        if let Some(ref sys) = system_msg {
            candidate.push(sys.clone());
        }
        candidate.extend(non_system[i..].iter().cloned());
        let size = serde_json::to_string(&candidate).unwrap_or_default().len();
        if size <= MAX_CONVERSATION_BYTES {
            keep_from = i;
            break;
        }
        keep_from = i + 1;
    }

    let mut truncated: Vec<Message> = Vec::new();
    if let Some(sys) = system_msg {
        truncated.push(sys);
    }
    if keep_from < non_system.len() {
        truncated.extend(non_system[keep_from..].iter().cloned());
    } else {
        truncated.push(non_system.last().unwrap().clone());
    }

    let dropped = request.messages.len() - truncated.len();
    if dropped > 0 {
        tracing::info!(
            "Truncated context: {} messages dropped to stay under {}B provider limit (was {}B)",
            dropped,
            MAX_CONVERSATION_BYTES,
            full_json.len()
        );
    }
    request.messages = truncated;
}

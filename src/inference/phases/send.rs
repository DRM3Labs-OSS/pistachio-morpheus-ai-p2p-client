use crate::error::Result;
use crate::logs;
use crate::MorpheusClient;

pub(crate) struct SendResult {
    pub response_json: serde_json::Value,
    pub provider_addr: String,
    pub bid_id: String,
}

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

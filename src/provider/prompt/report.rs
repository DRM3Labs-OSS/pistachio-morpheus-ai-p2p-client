use crate::error::{Error, Result};

use crate::provider::client::ProviderClient;

impl ProviderClient {
    pub async fn request_provider_report(
        &self,
        provider_url: &str,
        session_id: &str,
    ) -> Result<(Vec<u8>, Vec<u8>)> {
        let request_id = uuid::Uuid::new_v4().to_string();
        let report_msg = self
            .mor_rpc
            .session_report_request(session_id, &request_id)?;

        tracing::info!(
            "Requesting provider report from {} for session {}",
            provider_url,
            &session_id[..12.min(session_id.len())]
        );

        let ctx = crate::morrpc::TcpContext {
            session_id: Some(session_id.to_string()),
            ..Default::default()
        };
        let response = match tokio::time::timeout(
            std::time::Duration::from_secs(10),
            self.mor_rpc
                .send_with_context(provider_url, &report_msg, &ctx),
        )
        .await
        {
            Ok(Ok(r)) => r,
            Ok(Err(e)) => {
                tracing::warn!(
                    "session.report TCP error for {}: {}",
                    &session_id[..12.min(session_id.len())],
                    e
                );
                return Err(Error::sdk("provider_report", format!("TCP error: {}", e)));
            }
            Err(_) => {
                tracing::warn!(
                    "session.report timeout for {}",
                    &session_id[..12.min(session_id.len())]
                );
                return Err(Error::sdk(
                    "provider_timeout",
                    "session.report timeout after 10s",
                ));
            }
        };

        if let Some(ref err) = response.error {
            tracing::warn!(
                "Provider returned error for session.report: code={}, msg={}",
                err.code,
                err.message
            );
        }

        let result = match response.result {
            Some(r) => {
                tracing::info!(
                    "Provider returned result for session.report: {}",
                    serde_json::to_string(&r)
                        .unwrap_or_default()
                        .chars()
                        .take(200)
                        .collect::<String>()
                );
                r
            }
            None => {
                let err_msg = response
                    .error
                    .map(|e| format!("code={}, msg={}", e.code, e.message))
                    .unwrap_or_else(|| "no result and no error".to_string());
                tracing::warn!(
                    "session.report got no result for {}: {}",
                    &session_id[..12.min(session_id.len())],
                    err_msg
                );
                return Err(Error::sdk(
                    "provider_report",
                    format!("session.report failed: {}", err_msg),
                ));
            }
        };

        let report: crate::morrpc::SessionReportRes = serde_json::from_value(result.clone())
            .map_err(|e| {
                tracing::warn!(
                    "Failed to parse provider report: {}. Raw: {}",
                    e,
                    serde_json::to_string(&result)
                        .unwrap_or_default()
                        .chars()
                        .take(200)
                        .collect::<String>()
                );
                Error::sdk("provider_report", format!("Failed to parse report: {}", e))
            })?;

        let receipt_hex = report.message.strip_prefix("0x").unwrap_or(&report.message);
        let sig_hex = report
            .signed_report
            .strip_prefix("0x")
            .unwrap_or(&report.signed_report);

        let receipt_bytes = hex::decode(receipt_hex)
            .map_err(|e| Error::sdk("provider_report", format!("Invalid receipt hex: {}", e)))?;
        let sig_bytes = hex::decode(sig_hex)
            .map_err(|e| Error::sdk("provider_report", format!("Invalid signature hex: {}", e)))?;

        tracing::info!(
            "Got provider report for session {} ({} byte receipt, {} byte sig)",
            &session_id[..12.min(session_id.len())],
            receipt_bytes.len(),
            sig_bytes.len()
        );

        Ok((receipt_bytes, sig_bytes))
    }
}

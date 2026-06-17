use super::types::MorpheusClient;

impl MorpheusClient {
    pub async fn build_bid_model_id_map(&self) -> std::collections::HashMap<String, String> {
        let data = self.marketplace.get().await;
        let mut map = std::collections::HashMap::new();
        for provider in &data.providers {
            for bid in &provider.bids {
                if !bid.bid_id.is_empty() && !bid.model_id.is_empty() {
                    map.insert(bid.bid_id.to_lowercase(), bid.model_id.to_lowercase());
                }
            }
        }
        map
    }

    pub async fn find_provider_with_bid_from_cache(
        &self,
        model_name: &str,
    ) -> Option<(String, String, String, String, String, u128)> {
        self.find_all_bids_from_cache(model_name)
            .await
            .into_iter()
            .next()
    }

    pub async fn find_all_bids_from_cache(
        &self,
        model_name: &str,
    ) -> Vec<(String, String, String, String, String, u128)> {
        let data = self.marketplace.get().await;
        let model_lower = model_name.to_lowercase();

        let mut matching_bids: Vec<(String, String, String, String, String, u128)> = Vec::new();

        for provider in &data.providers {
            if provider.endpoint.trim().is_empty() {
                continue;
            }
            for bid in &provider.bids {
                let bid_lower = bid.model_name.to_lowercase();

                let matched = if bid_lower == model_lower {
                    true
                } else if model_lower.contains(':') {
                    let base = model_lower.split(':').next().unwrap_or(&model_lower);
                    bid_lower == base
                } else {
                    false
                };

                if matched {
                    if self.is_bid_quarantined(&bid.bid_id).await {
                        tracing::debug!(
                            "Skipping quarantined bid {}",
                            &bid.bid_id[..16.min(bid.bid_id.len())]
                        );
                        continue;
                    }
                    let price: u128 = bid.price_per_second.parse().unwrap_or(0);
                    matching_bids.push((
                        provider.address.clone(),
                        bid.bid_id.clone(),
                        provider.endpoint.clone(),
                        bid.model_name.clone(),
                        bid.model_id.clone(),
                        price,
                    ));
                }
            }
        }

        matching_bids.sort_by(|a, b| a.5.cmp(&b.5));

        if matching_bids.is_empty() {
            tracing::warn!(
                category = "system",
                model = %model_name,
                providers = data.provider_count,
                bids = data.total_bids,
                "No providers found for model '{}' ({} providers, {} bids in cache)",
                if model_name.starts_with("0x") && model_name.len() > 20 { &model_name[..12] } else { model_name },
                data.provider_count,
                data.total_bids
            );
        } else {
            tracing::info!(
                "Found {} cached bids for '{}' (cheapest: {} wei/sec)",
                matching_bids.len(),
                model_name,
                matching_bids.first().map(|b| b.5).unwrap_or(0)
            );
        }

        matching_bids
    }
}

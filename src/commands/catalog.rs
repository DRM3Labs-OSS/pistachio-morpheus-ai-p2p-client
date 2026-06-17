use crate::cli::*;
use rusty_mor_staked_inference_sdk::{
    ChatRequest, HealthStatus, Message, ModelFamily, ModelFilter, ModelSize, MorpheusClient,
    SelectionStrategy,
};
use std::time::Instant;

pub async fn handle_catalog(output: OutputFormat, action: CatalogAction) -> anyhow::Result<()> {
    let client = MorpheusClient::from_env().await?;
    match action {
        CatalogAction::List => {
            let catalog = client.catalog.read().await;
            let summary = catalog.summary().await;
            match output {
                OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&summary)?),
                OutputFormat::Text => {
                    println!(
                        "Models: {} (age: {}s, stale: {})",
                        summary.total_models, summary.static_age_secs, summary.static_stale
                    );
                    println!(
                        "Stakes: {} sessions, {} lanes ({} active)",
                        summary.total_sessions, summary.total_lanes, summary.active_lanes
                    );
                    println!();
                    for model in &summary.models {
                        let lanes = model.lanes.unwrap_or(0);
                        let health = model
                            .health
                            .as_ref()
                            .map(|h| format!("{:?}", h))
                            .unwrap_or_else(|| "unknown".to_string());
                        println!("  {} - {} lanes, {}", model.id, lanes, health);
                    }
                }
            }
        }
        CatalogAction::Refresh => {
            println!("Refreshing catalog...");
            client.refresh_catalog().await?;
            println!("Done.");
        }
        CatalogAction::Probe { model, count } => {
            let models_to_probe: Vec<String> = if let Some(m) = model {
                vec![m]
            } else {
                let catalog = client.catalog.read().await;
                catalog.model_ids()
            };

            println!(
                "Probing {} models ({} requests each)...",
                models_to_probe.len(),
                count
            );
            println!();

            for model_id in &models_to_probe {
                print!("  {} ... ", model_id);
                std::io::Write::flush(&mut std::io::stdout())?;

                let mut successes = 0;
                let mut total_latency = 0u128;

                for _ in 0..count {
                    let start = Instant::now();
                    let request = ChatRequest {
                        model: model_id.clone(),
                        messages: vec![Message::user("Say 'hello' and nothing else.")],
                        max_tokens: Some(10),
                        ..Default::default()
                    };

                    match client.chat(request, None).await {
                        Ok(_) => {
                            let latency = start.elapsed().as_millis();
                            successes += 1;
                            total_latency += latency;
                            let catalog = client.catalog.read().await;
                            catalog.record_success(model_id, latency as u32).await;
                        }
                        Err(e) => {
                            let catalog = client.catalog.read().await;
                            catalog.record_failure(model_id, &e.to_string()).await;
                        }
                    }
                }

                let success_rate = (successes as f32 / count as f32) * 100.0;
                let avg_latency = if successes > 0 {
                    total_latency / successes as u128
                } else {
                    0
                };

                let status = if success_rate >= 95.0 {
                    "healthy"
                } else if success_rate >= 50.0 {
                    "degraded"
                } else {
                    "broken"
                };

                println!(
                    "{:.0}% success, {}ms avg -> {}",
                    success_rate, avg_latency, status
                );
            }

            println!();
            println!("Probing complete.");
        }
        CatalogAction::Filter {
            family,
            size_min,
            healthy,
            capacity,
        } => {
            let mut filter = ModelFilter::new();

            if let Some(f) = family {
                let fam = match f.to_lowercase().as_str() {
                    "llama" => ModelFamily::Llama,
                    "qwen" => ModelFamily::Qwen,
                    "mistral" => ModelFamily::Mistral,
                    "hermes" => ModelFamily::Hermes,
                    "glm" => ModelFamily::Glm,
                    "gpt" => ModelFamily::Gpt,
                    "kimi" => ModelFamily::Kimi,
                    "minimax" => ModelFamily::MiniMax,
                    "venice" => ModelFamily::Venice,
                    _ => ModelFamily::Other(f),
                };
                filter = filter.family(fam);
            }

            if let Some(s) = size_min {
                let size = match s.to_lowercase().as_str() {
                    "tiny" => ModelSize::Tiny,
                    "small" => ModelSize::Small,
                    "medium" => ModelSize::Medium,
                    "large" => ModelSize::Large,
                    "xlarge" => ModelSize::XLarge,
                    "massive" => ModelSize::Massive,
                    _ => ModelSize::Medium,
                };
                filter = filter.size_min(size);
            }

            if healthy {
                filter = filter.health_min(HealthStatus::Healthy);
            }

            if capacity {
                filter = filter.has_capacity(true);
            }

            let catalog = client.catalog.read().await;
            let preview = catalog.preview(&filter).await;

            match output {
                OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&preview)?),
                OutputFormat::Text => {
                    println!("Filter matches {} models:", preview.count);
                    println!("  Total available lanes: {}", preview.total_lanes_available);
                    println!("  Has capacity: {}", preview.has_capacity);
                    println!();
                    for id in &preview.model_ids {
                        println!("  {}", id);
                    }
                    if preview.count > 0 {
                        if let Some(selected) =
                            catalog.select(&filter, SelectionStrategy::Random).await
                        {
                            println!();
                            println!("Random selection: {}", selected.id);
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

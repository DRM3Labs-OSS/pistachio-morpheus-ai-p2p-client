mod client;
mod json;
mod prompts;
mod report;
mod runner;
mod stats;
mod types;

use std::time::Duration;

use client::{build_client, claim_lane, get_models, release_claim};
use json::build_json_report;
use prompts::select_prompts;
use report::format_report;
use runner::hammer_model;
use types::ClaimRecord;

#[allow(clippy::too_many_arguments)]
pub async fn handle_benchmark(
    url: String,
    max_tokens: u32,
    duration: u64,
    max_models: usize,
    lanes_per_model: usize,
    timeout: u64,
    delay: u64,
    models: Option<String>,
    api_key: Option<String>,
    output: Option<String>,
) -> anyhow::Result<()> {
    let key = api_key
        .or_else(|| std::env::var("PISTACHIO_API_KEY").ok())
        .or_else(|| std::env::var("GATEWAY_API_KEY").ok());

    let key = match key {
        Some(k) => k,
        None => {
            anyhow::bail!(
                "API key required. Set --api-key, PISTACHIO_API_KEY, or GATEWAY_API_KEY."
            );
        }
    };

    let client = build_client(&key);
    let prompts = select_prompts(max_tokens);
    let timeout_dur = Duration::from_millis(timeout);
    let delay_dur = Duration::from_millis(delay);
    let duration_dur = Duration::from_secs(duration);
    let claim_all = lanes_per_model == 0;

    println!("Pistachio Benchmark");
    println!("  Target:     {}", url);
    println!("  Duration:   {}s per model", duration);
    println!("  Timeout:    {}ms per request", timeout);
    println!("  Max tokens: {}", max_tokens);
    if claim_all {
        println!("  Lanes:      all available per model");
    } else {
        println!("  Lanes:      {} per model", lanes_per_model);
    }
    println!();

    println!("Fetching models...");
    let model_list = get_models(&client, &url, models.as_deref(), max_models).await?;
    if model_list.is_empty() {
        anyhow::bail!("No models with available lanes");
    }
    let total_available: u32 = model_list.iter().map(|(_, a)| *a).sum();
    for (m, a) in &model_list {
        println!("  {} ({} lanes available)", m, a);
    }

    println!("\nClaiming lanes...");
    let mut claims: Vec<(String, String, String, String)> = Vec::new();
    let mut claim_records: Vec<ClaimRecord> = Vec::new();
    for (model, available) in &model_list {
        let target = if claim_all {
            (*available).max(1) as usize
        } else if *available == 0 {
            lanes_per_model
        } else {
            (lanes_per_model as u32).min(*available) as usize
        };
        let mut claimed_for_model = 0usize;
        for _ in 0..target {
            match claim_lane(&client, &url, model).await {
                Ok((cid, sid, prov)) => {
                    claimed_for_model += 1;
                    println!(
                        "  {}: lane {}/{} claimed {}",
                        model, claimed_for_model, target, &cid,
                    );
                    claim_records.push(ClaimRecord {
                        model: model.clone(),
                        claim_id: cid.clone(),
                        session_id: sid.clone(),
                        provider: prov.clone(),
                    });
                    claims.push((model.clone(), cid, sid, prov));
                }
                Err(e) => {
                    if claimed_for_model == 0 {
                        println!("  {}: SKIP - {}", model, e);
                    } else {
                        println!(
                            "  {}: stopped at {}/{} - {}",
                            model, claimed_for_model, target, e
                        );
                    }
                    break;
                }
            }
        }
    }
    if claims.is_empty() {
        anyhow::bail!("No lanes claimed");
    }
    let total_lanes = claims.len();
    let model_count = model_list.len();
    println!(
        "  Claimed: {} of {} available lanes across {} models",
        total_lanes, total_available, model_count
    );

    println!(
        "\nRunning {}s benchmark on {} lane(s)...\n",
        duration, total_lanes
    );
    let mut handles = Vec::new();
    for (i, (model, cid, sid, prov)) in claims.iter().cloned().enumerate() {
        let c = client.clone();
        let u = url.clone();
        let p: Vec<&'static str> = prompts.to_vec();
        let label = if total_lanes > model_count {
            format!("{} [{}]", model, i)
        } else {
            model.clone()
        };
        let model_for_request = model.clone();
        handles.push(tokio::spawn(async move {
            hammer_model(
                &c,
                &u,
                label,
                model_for_request,
                cid,
                sid,
                prov,
                &p,
                max_tokens,
                duration_dur,
                delay_dur,
                timeout_dur,
            )
            .await
        }));
    }

    let mut results = Vec::new();
    for h in handles {
        results.push(h.await?);
    }

    println!("\nReleasing claims...");
    for (_, cid, _, _) in &claims {
        release_claim(&client, &url, cid).await;
    }
    println!("  Released {} claims", claims.len());

    format_report(
        &results,
        &url,
        duration,
        timeout,
        max_tokens,
        total_lanes,
        model_count,
    );

    if let Some(path) = output {
        let lanes_label = if claim_all {
            "all".to_string()
        } else {
            lanes_per_model.to_string()
        };
        let report = build_json_report(
            &mut results,
            &claim_records,
            &url,
            max_tokens,
            duration,
            timeout,
            delay,
            &lanes_label,
            models,
            prompts,
            total_lanes,
        );
        let json = serde_json::to_string_pretty(&report)?;
        std::fs::write(&path, &json)?;
        println!("\nJSON report written to {}", path);
    }

    Ok(())
}

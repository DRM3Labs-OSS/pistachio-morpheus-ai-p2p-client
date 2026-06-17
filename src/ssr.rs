//! Server-side rendering (SSR) for the dashboard HTML.
//!
//! Injects real data into index.html so bots and humans see content
//! before React hydrates.

use crate::MorpheusClient;

struct PageMeta {
    title: &'static str,
    description: &'static str,
}

fn page_meta(path: &str) -> PageMeta {
    let segment = path.trim_start_matches('/').split('/').next().unwrap_or("");
    match segment {
        "marketplace" => PageMeta { title: "Pistachio — Marketplace", description: "Live provider bids and model pricing on the Morpheus AI network." },
        "sessions" => PageMeta { title: "Pistachio — Sessions", description: "Active staked inference sessions. Lock MOR, get AI compute, reclaim on close." },
        "models" => PageMeta { title: "Pistachio — Models", description: "AI model catalog with health status, context windows, and provider availability." },
        "chat" => PageMeta { title: "Pistachio — Chat", description: "Chat with AI models on the Morpheus network. OpenAI and Anthropic compatible." },
        "wallet" => PageMeta { title: "Pistachio — Wallet", description: "MOR and ETH balances, stake management, and session accounting." },
        "logs" => PageMeta { title: "Pistachio — Logs", description: "Real-time structured SDK logs and inference traces." },
        "load-test" => PageMeta { title: "Pistachio — Load Test", description: "Stress test Morpheus AI providers with concurrent inference requests." },
        "api-keys" => PageMeta { title: "Pistachio — API Keys", description: "Manage gateway API keys with rate limits and model restrictions." },
        "api" => PageMeta { title: "Pistachio — API Docs", description: "Interactive API playground. OpenAI and Anthropic compatible endpoints." },
        "stake-plans" => PageMeta { title: "Pistachio — Stake Plans", description: "Automated staking templates. Set targets per model and let the plan manager handle restaking." },
        _ => PageMeta { title: "Pistachio — AI Inference SDK | DRM3", description: "Morpheus AI consumer node and gateway. Multi-provider AI routing, wallet-based auth, and MOR-staked access." },
    }
}

/// Inject SSR dashboard content into index.html.
///
/// Bots see the same content as humans. React hydrates over it on load.
pub async fn inject_ssr(html: &[u8], client: &MorpheusClient, path: &str) -> Vec<u8> {
    let html_str = String::from_utf8_lossy(html);
    let lane_stats = client.lane_stats().await;
    let cache_status = client.marketplace.status().await;
    let marketplace = client.marketplace.get().await;
    let model_names = client.model_names.read().await;

    // Collect unique model names sorted
    let mut models: Vec<&String> = model_names.values().collect();
    models.sort();
    models.dedup();

    // Server data JSON for React hydration (faster first paint)
    let server_data = serde_json::json!({
        "health": {
            "status": "ok",
            "version": env!("CARGO_PKG_VERSION"),
            "totalLanes": lane_stats.max,
            "activeLanes": lane_stats.active,
            "cache": {
                "url": cache_status.url,
                "connected": cache_status.connected,
                "ageSeconds": cache_status.cache_age_secs,
                "providers": cache_status.provider_count,
                "bids": cache_status.total_bids,
                "lastFetchMs": cache_status.last_fetch_ms,
                "error": cache_status.error,
            }
        },
        "modelCount": models.len(),
        "modelNames": &models,
        "providerCount": cache_status.provider_count,
        "bidCount": cache_status.total_bids,
    });

    let script = format!(
        "<script>window.__SERVER_DATA__={};</script>",
        serde_json::to_string(&server_data)
            .unwrap_or_default()
            .replace('<', "\\u003c")
    );

    // --- Build real visible HTML dashboard ---
    // Stat cards row
    let stats_row = format!(
        r#"<div style="display:grid;grid-template-columns:repeat(3,1fr);gap:16px;margin-bottom:24px">
<div style="background:#1c1917;border:1px solid #44403c;border-radius:12px;padding:16px;text-align:center">
<div style="font-size:28px;font-weight:700;color:#22d3ee">{}</div>
<div style="font-size:10px;color:#78716c;text-transform:uppercase;margin-top:4px">Providers</div>
</div>
<div style="background:#1c1917;border:1px solid #44403c;border-radius:12px;padding:16px;text-align:center">
<div style="font-size:28px;font-weight:700;color:#22d3ee">{}</div>
<div style="font-size:10px;color:#78716c;text-transform:uppercase;margin-top:4px">Active Bids</div>
</div>
<div style="background:#1c1917;border:1px solid #44403c;border-radius:12px;padding:16px;text-align:center">
<div style="font-size:28px;font-weight:700;color:#a78bfa">{}</div>
<div style="font-size:10px;color:#78716c;text-transform:uppercase;margin-top:4px">Available Models</div>
</div>
</div>"#,
        cache_status.provider_count,
        cache_status.total_bids,
        models.len(),
    );

    // Model cards grid
    let model_cards: String = models
        .iter()
        .map(|name| {
            let bid_count = marketplace
                .providers
                .iter()
                .flat_map(|p| &p.bids)
                .filter(|b| &b.model_name == *name)
                .count();
            format!(
                r#"<div style="background:linear-gradient(to bottom,rgba(20,83,45,0.15),rgba(28,25,23,0.8));border:1px solid rgba(34,197,94,0.15);border-radius:12px;padding:16px">
<div style="display:flex;justify-content:space-between;align-items:start;margin-bottom:8px">
<span style="color:#fff;font-weight:500;font-size:14px">{}</span>
{}</div>
<div style="font-size:11px;color:#78716c">{} provider{}</div>
</div>"#,
                name,
                if bid_count > 0 {
                    format!(
                        r#"<span style="color:#4ade80;font-size:12px;font-weight:600">{} bid{}</span>"#,
                        bid_count,
                        if bid_count != 1 { "s" } else { "" }
                    )
                } else {
                    String::new()
                },
                bid_count,
                if bid_count != 1 { "s" } else { "" },
            )
        })
        .collect::<Vec<_>>()
        .join("\n");

    // Provider table rows
    let provider_rows: String = marketplace
        .providers
        .iter()
        .map(|p| {
            let addr = &p.address;
            let short_addr = if addr.len() > 12 {
                format!("{}...{}", &addr[..6], &addr[addr.len() - 4..])
            } else {
                addr.clone()
            };
            let model_list: Vec<&str> = p.bids.iter().map(|b| b.model_name.as_str()).collect();
            format!(
                r#"<tr style="border-bottom:1px solid #292524">
<td style="padding:8px 12px;color:#fff;font-family:monospace">{}</td>
<td style="padding:8px 12px;color:#a8a29e">{}</td>
<td style="padding:8px 12px;color:#4ade80;text-align:right">{}</td>
</tr>"#,
                short_addr,
                model_list.join(", "),
                p.bids.len(),
            )
        })
        .collect::<Vec<_>>()
        .join("\n");

    // Full SSR content
    let ssr_html = format!(
        r#"<div id="ssr-content" style="font-family:'IBM Plex Mono',monospace;color:#d6d3d1;background:#0c0a09;min-height:100vh;padding:24px;max-width:1200px;margin:0 auto">
<div style="margin-bottom:24px">
<h1 style="font-size:24px;font-weight:700;color:#fff;margin:0">Dashboard</h1>
<p style="color:#a8a29e;margin:4px 0 0 0">P2P inference on the Morpheus network</p>
</div>

{}

<div style="background:#1c1917;border:1px solid #44403c;border-radius:12px;padding:20px;margin-bottom:24px">
<div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:16px">
<div>
<h2 style="font-size:16px;font-weight:600;color:#fff;margin:0">Morpheus Models</h2>
<p style="font-size:12px;color:#78716c;margin:4px 0 0 0">{} models available on the network</p>
</div>
</div>
<div style="display:grid;grid-template-columns:repeat(3,1fr);gap:12px">
{}
</div>
</div>

<div style="background:#1c1917;border:1px solid #44403c;border-radius:12px;padding:20px;margin-bottom:24px">
<h2 style="font-size:16px;font-weight:600;color:#fff;margin:0 0 16px 0">Compute Providers</h2>
<table style="width:100%;border-collapse:collapse;font-size:13px">
<thead>
<tr style="border-bottom:1px solid #44403c">
<th style="text-align:left;padding:8px 12px;color:#a8a29e;font-weight:500">Address</th>
<th style="text-align:left;padding:8px 12px;color:#a8a29e;font-weight:500">Models</th>
<th style="text-align:right;padding:8px 12px;color:#a8a29e;font-weight:500">Bids</th>
</tr>
</thead>
<tbody>
{}
</tbody>
</table>
</div>

<div style="background:#1c1917;border:1px solid #44403c;border-radius:12px;padding:20px;margin-bottom:24px">
<h2 style="font-size:16px;font-weight:600;color:#fff;margin:0 0 12px 0">Getting Started</h2>
<div style="font-size:13px;color:#a8a29e;line-height:1.8">
<p style="margin:0 0 8px 0"><strong style="color:#fff">1.</strong> Build from source: <code style="background:#292524;padding:2px 8px;border-radius:4px;color:#4ade80">cargo build --release</code> (or download a release-channel binary)</p>
<p style="margin:0 0 8px 0"><strong style="color:#fff">2.</strong> Configure your wallet with MOR tokens on Base</p>
<p style="margin:0 0 8px 0"><strong style="color:#fff">3.</strong> Stake MOR on a model to open an inference session</p>
<p style="margin:0 0 8px 0"><strong style="color:#fff">4.</strong> Chat directly with AI providers — no middlemen, fully on-chain</p>
</div>
</div>

<div style="font-size:11px;color:#57534e;text-align:center;padding:16px 0">
<p style="margin:0">Pistachio v{} — Powered by <a href="https://drm3.network" style="color:#22c55e;text-decoration:none">DRM3 Labs Corp.</a></p>
<p style="margin:4px 0 0 0">Decentralized AI inference on the <a href="https://mor.org" style="color:#22c55e;text-decoration:none">Morpheus</a> network</p>
</div>
</div>
<script>
// Remove SSR content once React mounts — React takes over #root
(function(){{var s=document.getElementById('ssr-content');if(s){{var o=new MutationObserver(function(){{if(document.getElementById('root').children.length>1){{s.remove();o.disconnect()}}}});o.observe(document.getElementById('root'),{{childList:true}})}}}})();
</script>"#,
        stats_row,
        models.len(),
        model_cards,
        provider_rows,
        env!("CARGO_PKG_VERSION"),
    );

    let meta = page_meta(path);
    let base_url = std::env::var("GATEWAY_BASE_URL").unwrap_or_else(|_| "http://localhost:19377".to_string());
    let og_url = if path == "/" || path.is_empty() {
        base_url.to_string()
    } else {
        format!("{}{}", base_url, path)
    };

    html_str
        .replace("</head>", &format!("{}\n</head>", script))
        .replace(
            "<div id=\"root\"></div>",
            &format!("<div id=\"root\">{}</div>", ssr_html),
        )
        .replace("<title>Pistachio — AI Inference SDK | DRM3</title>", &format!("<title>{}</title>", meta.title))
        .replace("content=\"Pistachio — AI Inference SDK by DRM3\"", &format!("content=\"{}\"", meta.title))
        .replace("content=\"Open-source Morpheus inference client. Multi-provider AI routing, wallet-based auth, and MOR-staked access. OpenAI and Anthropic compatible.\"", &format!("content=\"{}\"", meta.description))
        .replace("content=\"https://pistachio.inference.drm3.network\"", &format!("content=\"{}\"", og_url))
        .into_bytes()
}

//! Public static HTML landing page for `GATEWAY_DEMO_MODE=true` deployments.
//!
//! Gives OSS visitors a fast, zero-JS-framework introduction to Pistachio with
//! live pool telemetry from `/inference/health` and an "Enter App" CTA that
//! launches directly into the Morpheus splash screen and live demo dashboard.

pub(super) fn serve_landing_page() -> axum::http::Response<axum::body::Body> {
    let version = env!("CARGO_PKG_VERSION");
    let html = format!(
        r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Pistachio — Open-Source Morpheus P2P AI Client &amp; Gateway</title>
<link rel="icon" type="image/svg+xml" href="/favicon.svg">
<link rel="icon" type="image/png" href="/logos/pistachio-icon-128.png">
<link rel="preconnect" href="https://fonts.googleapis.com">
<link href="https://fonts.googleapis.com/css2?family=IBM+Plex+Mono:wght@400;500;600&family=IBM+Plex+Sans:wght@400;500;600;700&display=swap" rel="stylesheet">
<style>
:root{{--bg:#0b0d10;--elev:#12151b;--card:#161a22;--border:#262d3b;--border-hi:#343e52;--text:#eef1f6;--muted:#98a2b3;--dim:#667085;--accent:#7ec850;--accent-soft:rgba(126,200,80,.12);--accent-border:rgba(126,200,80,.35);--radius:3px}}
*{{margin:0;padding:0;box-sizing:border-box}}
body{{background:radial-gradient(circle at 18% 0%,rgba(126,200,80,.09),transparent 42%),var(--bg);color:var(--text);font-family:'IBM Plex Sans',-apple-system,BlinkMacSystemFont,sans-serif;min-height:100vh;display:flex;flex-direction:column;line-height:1.55;-webkit-font-smoothing:antialiased}}
a{{color:inherit;text-decoration:none}}
.nav{{border-bottom:1px solid var(--border);background:rgba(11,13,16,.88);backdrop-filter:blur(10px)}}
.nav-inner{{max-width:1080px;margin:0 auto;padding:14px 24px;display:flex;align-items:center;justify-content:space-between;gap:16px;flex-wrap:wrap}}
.brand{{display:flex;align-items:center;gap:10px;font-weight:600;letter-spacing:-.01em}}
.brand-icon{{width:26px;height:26px;border-radius:6px;box-shadow:0 0 12px rgba(52,211,153,0.28)}}
.tag{{font-family:'IBM Plex Mono',monospace;font-size:11px;padding:2px 7px;border-radius:var(--radius);border:1px solid var(--accent-border);background:var(--accent-soft);color:var(--accent)}}
.nav-links{{display:flex;align-items:center;gap:18px;font-size:13px;color:var(--muted)}}
.nav-links a:hover{{color:var(--text)}}
.main{{flex:1;max-width:1080px;width:100%;margin:0 auto;padding:56px 24px 64px}}
.eyebrow{{font-family:'IBM Plex Mono',monospace;font-size:11px;letter-spacing:.1em;text-transform:uppercase;color:var(--accent);display:inline-flex;align-items:center;gap:8px;padding:4px 10px;border:1px solid var(--accent-border);background:var(--accent-soft);border-radius:var(--radius);margin-bottom:20px}}
h1{{font-size:clamp(30px,4.5vw,46px);font-weight:700;letter-spacing:-.03em;line-height:1.12;max-width:760px;margin-bottom:18px}}
.lead{{font-size:16px;color:var(--muted);max-width:660px;margin-bottom:28px}}
.cta-row{{display:flex;align-items:center;gap:12px;flex-wrap:wrap;margin-bottom:36px}}
.btn{{display:inline-flex;align-items:center;gap:8px;padding:11px 20px;border-radius:var(--radius);font-size:14px;font-weight:600;border:1px solid var(--border-hi);background:var(--card);color:var(--text);transition:all .15s ease;cursor:pointer}}
.btn:hover{{border-color:var(--muted)}}
.btn-primary{{background:var(--accent);border-color:var(--accent);color:#0b0d10}}
.btn-primary:hover{{filter:brightness(1.07)}}
.status-strip{{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));border:1px solid var(--border);border-radius:var(--radius);background:var(--elev);margin-bottom:32px}}
.status-cell{{padding:16px 18px;border-right:1px solid var(--border)}}
.status-cell:last-child{{border-right:none}}
.k-label{{font-family:'IBM Plex Mono',monospace;font-size:10px;text-transform:uppercase;letter-spacing:.08em;color:var(--dim);margin-bottom:6px}}
.k-val{{font-family:'IBM Plex Mono',monospace;font-size:18px;font-weight:600;color:var(--text)}}
.k-val.ok{{color:var(--accent)}}
.k-sub{{font-size:12px;color:var(--muted);margin-top:3px}}
.grid{{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:16px;margin-bottom:32px}}
.card{{background:var(--card);border:1px solid var(--border);border-radius:var(--radius);padding:20px}}
.card h2{{font-size:15px;font-weight:600;margin-bottom:8px}}
.card p{{font-size:13px;color:var(--muted);line-height:1.6}}
.code-card{{background:#0d1015;border:1px solid var(--border);border-radius:var(--radius);padding:18px 20px;font-family:'IBM Plex Mono',monospace;font-size:12px;color:#d0d7e3;overflow-x:auto;line-height:1.65}}
.code-title{{font-family:'IBM Plex Mono',monospace;font-size:11px;text-transform:uppercase;letter-spacing:.08em;color:var(--muted);margin-bottom:10px;display:flex;justify-content:space-between;gap:12px;flex-wrap:wrap}}
.footer{{border-top:1px solid var(--border);padding:18px 24px;font-size:12px;color:var(--dim)}}
.footer-inner{{max-width:1080px;margin:0 auto;display:flex;justify-content:space-between;gap:12px;flex-wrap:wrap}}
@media(max-width:820px){{.status-strip{{grid-template-columns:repeat(2,1fr)}}.status-cell{{border-bottom:1px solid var(--border)}}.grid{{grid-template-columns:1fr}}}}
</style>
</head>
<body>
<header class="nav">
  <div class="nav-inner">
    <div class="brand">
      <img src="/logos/pistachio-icon-128.png" alt="Pistachio" class="brand-icon" width="26" height="26">
      <span>Pistachio</span>
      <span class="tag">v{version} · LIVE DEMO</span>
    </div>
    <nav class="nav-links">
      <a href="https://github.com/DRM3Labs-OSS/pistachio-morpheus-ai-p2p-client" target="_blank" rel="noopener">GitHub (OSS)</a>
      <a href="https://github.com/DRM3Labs-OSS/pistachio-morpheus-ai-p2p-client/blob/main/docs/runbooks/deploying.md" target="_blank" rel="noopener">Fly.io Deploy Guide</a>
      <a href="https://morscan.io" target="_blank" rel="noopener">MorScan</a>
      <a href="/auth/login">Admin Sign In</a>
    </nav>
  </div>
</header>

<main class="main">
  <div class="eyebrow"><span>●</span> MORPHEUS P2P ON BASE MAINNET · OPEN-SOURCE GATEWAY</div>
  <h1>Decentralized AI inference powered by refundable MOR stake.</h1>
  <p class="lead">
    <strong>Pistachio</strong> is a single-binary Rust client and local/VPC AI gateway for the Morpheus P2P compute network. Stake MOR directly against Base mainnet providers with ECIES-encrypted TCP streaming, OpenAI &amp; Anthropic SSE compatibility, and automated session lifecycle management.
  </p>

  <div class="cta-row">
    <a class="btn btn-primary" href="/inference">Enter App &rarr;</a>
    <a class="btn" href="/inference/chat">Open Live Demo Chat</a>
    <a class="btn" href="https://github.com/DRM3Labs-OSS/pistachio-morpheus-ai-p2p-client" target="_blank" rel="noopener">Self-Host OSS (MIT)</a>
  </div>

  <section class="status-strip" aria-label="Live gateway status">
    <div class="status-cell">
      <div class="k-label">Gateway Status</div>
      <div class="k-val ok" id="st-health">Checking…</div>
      <div class="k-sub">Public read-only demo</div>
    </div>
    <div class="status-cell">
      <div class="k-label">Staked Lanes</div>
      <div class="k-val" id="st-lanes">—</div>
      <div class="k-sub">Concurrent P2P sessions</div>
    </div>
    <div class="status-cell">
      <div class="k-label">Base Network</div>
      <div class="k-val" id="st-providers">—</div>
      <div class="k-sub" id="st-bids">Indexed marketplace bids</div>
    </div>
    <div class="status-cell">
      <div class="k-label">Protocols</div>
      <div class="k-val">OpenAI + Anthropic</div>
      <div class="k-sub">Token-live SSE · 100K+ ctx</div>
    </div>
  </section>

  <section class="grid">
    <div class="card">
      <h2>Direct P2P, Zero Proxy</h2>
      <p>Connects straight from your machine or VPC to Morpheus Base mainnet providers over ECIES-encrypted TCP sockets — no centralized router sitting between your prompts and the model.</p>
    </div>
    <div class="card">
      <h2>Drop-In for Claude Code &amp; SDKs</h2>
      <p>Exposes standard <code>/inference/v1/chat/completions</code> and <code>/inference/v1/messages</code> endpoints with token-live SSE streaming, reasoning deltas, and 10 MB request bodies for 100K+ token prompts.</p>
    </div>
    <div class="card">
      <h2>Hands-Free Staking Lifecycle</h2>
      <p>Built-in Auto-Staker, signed-report Auto-Reclaim, and automatic <code>withdrawUserStakes</code> sweep once Base Diamond&rsquo;s ~24h hold unlocks. Deploy your own wallet on Fly.io or Docker in minutes.</p>
    </div>
  </section>

  <section class="code-card">
    <div class="code-title">
      <span>Self-Host Your Own Pistachio Instance</span>
      <span>Demo mode here is read-only for wallet &amp; staking controls</span>
    </div>
<pre>git clone https://github.com/DRM3Labs-OSS/pistachio-morpheus-ai-p2p-client.git
cd pistachio-morpheus-ai-p2p-client &amp;&amp; cargo build --release
./target/release/pistachio serve   # http://127.0.0.1:19377</pre>
  </section>
</main>

<footer class="footer">
  <div class="footer-inner">
    <span>Pistachio v{version} &middot; Open Source (MIT) &middot; DRM3 Labs</span>
    <span><a href="/inference">Enter App</a> &middot; <a href="/auth/login">Operator Sign In</a></span>
  </div>
</footer>

<script>
fetch('/inference/health')
  .then(function(r){{return r.ok ? r.json() : null;}})
  .then(function(d){{
    if(!d) return;
    var h = document.getElementById('st-health');
    if(h) h.textContent = (d.status || 'ok').toUpperCase();
    var lanes = d.dependencies && d.dependencies.lanes;
    var l = document.getElementById('st-lanes');
    if(l && lanes) l.textContent = (lanes.total || 0) + ' total (' + (lanes.active || 0) + ' busy)';
    var ext = d.extended || {{}};
    var p = document.getElementById('st-providers');
    if(p && ext.providers) p.textContent = ext.providers + ' providers';
    var b = document.getElementById('st-bids');
    if(b && ext.bids) b.textContent = ext.bids + ' active bids on Base';
  }})
  .catch(function(){{}});
</script>
</body>
</html>"##,
        version = version
    );

    axum::http::Response::builder()
        .status(200)
        .header("content-type", "text/html; charset=utf-8")
        .header("cache-control", "no-cache")
        .body(axum::body::Body::from(html))
        .unwrap()
}

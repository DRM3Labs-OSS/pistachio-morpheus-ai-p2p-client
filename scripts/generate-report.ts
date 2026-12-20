#!/usr/bin/env npx tsx
/**
 * Generate an HTML throughput report from pistachio benchmark JSON output.
 *
 * Usage:
 *   npx tsx scripts/generate-report.ts results.json [--title "My Report"]
 *   npx tsx scripts/generate-report.ts test1.json test2.json test3.json
 *
 * Reads one or more JSON files produced by `pistachio benchmark --output`.
 * Writes an HTML report to stdout (pipe to file).
 */

import { readFileSync } from "fs";

interface BenchmarkReport {
  version: string;
  timestamp: string;
  config: {
    url: string;
    max_tokens: number;
    duration_secs: number;
    timeout_ms: number;
    lanes_per_model: string;
    delay_ms: number;
    models_requested: string | null;
  };
  prompts: string[];
  claims: { model: string; claim_id: string; session_id: string; provider: string }[];
  requests: {
    model: string;
    index: number;
    status: string;
    latency_ms: number;
    prompt_tokens: number;
    completion_tokens: number;
    total_tokens: number;
    prompt_index: number;
    content_preview: string;
    error: string | null;
  }[];
  models: {
    model: string;
    provider: string;
    requests: number;
    successes: number;
    failures: number;
    success_rate: number;
    prompt_tokens: number;
    completion_tokens: number;
    total_tokens: number;
    avg_latency_ms: number;
    p50_ms: number;
    p95_ms: number;
    min_ms: number;
    max_ms: number;
    tokens_per_min: number;
    avg_tokens_per_request: number;
    elapsed_secs: number;
    errors: string[];
  }[];
  totals: {
    requests: number;
    successes: number;
    failures: number;
    success_rate: number;
    prompt_tokens: number;
    completion_tokens: number;
    total_tokens: number;
    avg_latency_ms: number;
    p50_ms: number;
    p95_ms: number;
    tokens_per_min: number;
    avg_tokens_per_request: number;
    elapsed_secs: number;
    models_tested: number;
    lanes_claimed: number;
  };
}

function rateClass(rate: number): string {
  if (rate >= 0.95) return "pass";
  if (rate >= 0.7) return "degraded";
  return "fail";
}

function rateBadge(rate: number): string {
  if (rate >= 0.95) return `<span class="badge pass">Pass</span>`;
  if (rate >= 0.7) return `<span class="badge degraded">Degraded</span>`;
  return `<span class="badge fail">Fail</span>`;
}

function fmtRate(rate: number): string {
  return `${Math.round(rate * 100)}%`;
}

function fmtMs(ms: number): string {
  if (ms === 0) return "-";
  return ms < 1000 ? `${ms}ms` : `${(ms / 1000).toFixed(1)}s`;
}

function escapeHtml(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

function classifyError(err: string): string {
  if (err.includes("error sending request") || err.includes("timed out") || err.includes("timeout")) return "Timeout — provider did not respond within the configured timeout";
  if (err.includes("429")) return "Rate limited (429) — lane busy from a prior timed-out request";
  if (err.includes("500")) return "Server error (500) — provider returned an error response";
  if (err.includes("no_open_lane") || err.includes("No active session")) return "No lane — no session available for this model";
  if (err.includes("invalid signature")) return "Signature rejected — provider rejected the signed payload";
  return err.substring(0, 120);
}

function avgCompletionTokens(report: BenchmarkReport): number {
  const ok = report.requests.filter(r => r.status === "ok");
  if (ok.length === 0) return 0;
  return Math.round(ok.reduce((s, r) => s + r.completion_tokens, 0) / ok.length);
}

function avgPromptTokens(report: BenchmarkReport): number {
  const ok = report.requests.filter(r => r.status === "ok");
  if (ok.length === 0) return 0;
  return Math.round(ok.reduce((s, r) => s + r.prompt_tokens, 0) / ok.length);
}

function generateAggregateTable(reports: BenchmarkReport[]): string {
  let rows = "";
  for (const r of reports) {
    const rc = rateClass(r.totals.success_rate);
    const avgComp = avgCompletionTokens(r);
    const avgPrompt = avgPromptTokens(r);
    rows += `    <tr class="${rc}">
      <td>${r.config.max_tokens}</td>
      <td class="r">${r.config.duration_secs}s</td>
      <td class="r">${r.totals.requests}</td>
      <td class="r">${r.totals.successes}</td>
      <td class="r"><strong>${fmtRate(r.totals.success_rate)}</strong></td>
      <td class="r">${avgPrompt}</td>
      <td class="r">${avgComp}</td>
      <td class="r">${fmtMs(r.totals.avg_latency_ms)}</td>
      <td class="r">${r.totals.lanes_claimed}</td>
      <td>${rateBadge(r.totals.success_rate)}</td>
    </tr>\n`;
  }
  return `<table>
  <colgroup>
    <col style="width:10%"><col style="width:7%"><col style="width:7%">
    <col style="width:6%"><col style="width:8%"><col style="width:9%">
    <col style="width:10%"><col style="width:9%"><col style="width:6%"><col style="width:28%">
  </colgroup>
  <thead><tr>
    <th>Max Output Tokens</th><th class="r">Duration</th>
    <th class="r">Requests</th><th class="r">OK</th><th class="r">Success</th>
    <th class="r">Avg Prompt</th><th class="r">Avg Completion</th><th class="r nowrap">Avg Latency</th>
    <th class="r">Lanes</th><th>Verdict</th>
  </tr></thead>
  <tbody>
${rows}  </tbody>
</table>`;
}

function generateModelCards(report: BenchmarkReport): string {
  const sorted = [...report.models].sort((a, b) => b.success_rate - a.success_rate || b.successes - a.successes);
  const leader = sorted[0];
  let cards = "";
  for (const m of sorted) {
    const isLeader = m === leader;
    const borderColor = isLeader ? "border-color: #3B82F6;" : "";
    const headerBg = isLeader ? "background: #eff6ff;" : "background: #f0f0ff;";
    const badge = isLeader ? ' <span class="badge leader">Leader</span>' : "";
    const cellClass = m.success_rate >= 0.95 ? "cell-pass" : m.success_rate >= 0.7 ? "cell-degraded" : "cell-fail";

    const avgComp = m.successes > 0 ? Math.round(m.completion_tokens / m.successes) : 0;
    const avgPrompt = m.successes > 0 ? Math.round(m.prompt_tokens / m.successes) : 0;
    const classifiedErrors = [...new Set(m.errors.map(classifyError))];

    cards += `  <div class="model-card" style="${borderColor}">
    <div class="model-card-header" style="${headerBg}">${escapeHtml(m.model)}${badge}</div>
    <div class="model-card-body">
      <table>
        <thead><tr><th>Success</th><th>Requests</th><th>Avg Latency</th><th>Avg Prompt</th><th>Avg Output</th><th>p50</th><th>p95</th></tr></thead>
        <tbody><tr>
          <td class="${cellClass}"><strong>${fmtRate(m.success_rate)}</strong></td>
          <td class="c"><span class="mono">${m.successes}/${m.requests}</span></td>
          <td class="c">${fmtMs(m.avg_latency_ms)}</td>
          <td class="c">${avgPrompt > 0 ? avgPrompt + " tok" : "-"}</td>
          <td class="c">${avgComp > 0 ? avgComp + " tok" : "-"}</td>
          <td class="c"><span class="mono">${fmtMs(m.p50_ms)}</span></td>
          <td class="c"><span class="mono">${fmtMs(m.p95_ms)}</span></td>
        </tr></tbody>
      </table>
    </div>
    ${classifiedErrors.length > 0 ? `<div class="model-card-notes">${classifiedErrors.map(e => escapeHtml(e)).join("<br>")}</div>` : ""}
  </div>\n`;
  }
  return `<div class="model-grid">\n${cards}</div>`;
}

function generateReport(reports: BenchmarkReport[], title: string): string {
  const first = reports[0];
  const date = first.timestamp.split("T")[0];
  const providers = [...new Set(first.claims.map(c => c.provider))];

  let perTestModels = "";
  for (const r of reports) {
    perTestModels += `<h2>Max Output: ${r.config.max_tokens} tokens (${r.config.duration_secs}s test)</h2>\n`;
    perTestModels += generateModelCards(r) + "\n";
  }

  let claimRows = "";
  for (const c of first.claims) {
    claimRows += `    <tr><td>${escapeHtml(c.model)}</td><td class="mono">${c.claim_id}</td><td class="mono" style="font-size:7pt">${c.session_id.substring(0, 18)}...</td><td>${c.provider}</td></tr>\n`;
  }

  let promptRows = "";
  for (let i = 0; i < first.prompts.length; i++) {
    promptRows += `    <tr><td class="r">${i}</td><td style="font-size:8pt">${escapeHtml(first.prompts[i].substring(0, 200))}${first.prompts[i].length > 200 ? "..." : ""}</td></tr>\n`;
  }

  const commandRows = reports.map(r =>
    `    <tr><td>${r.config.max_tokens}</td><td><code>pistachio benchmark --url ${escapeHtml(r.config.url)} --max-tokens ${r.config.max_tokens} --duration ${r.config.duration_secs} --timeout ${r.config.timeout_ms} --output results.json</code></td></tr>`
  ).join("\n");

  return `<!DOCTYPE html>
<html>
<head>
<meta charset="utf-8">
<title>${escapeHtml(title)} - ${date}</title>
<style>
  @import url('https://fonts.googleapis.com/css2?family=IBM+Plex+Sans:wght@300;400;500;600;700&family=IBM+Plex+Mono:wght@400;500&display=swap');
  * { margin: 0; padding: 0; box-sizing: border-box; }
  body { font-family: 'IBM Plex Sans', -apple-system, sans-serif; font-size: 10pt; line-height: 1.6; color: #1e1b4b; background: #fff; max-width: 960px; margin: 0 auto; padding: 2cm; }
  .report-header { border-bottom: 3px solid #3B82F6; padding-bottom: 1.5rem; margin-bottom: 2rem; }
  .report-header h1 { font-size: 22pt; font-weight: 700; color: #1e1b4b; border: none; margin: 0 0 0.25rem 0; }
  .report-header .date { font-size: 12pt; font-weight: 300; color: #6b7280; margin-bottom: 1rem; }
  .report-header .meta-table td { border: none; font-size: 9pt; font-family: 'IBM Plex Mono', monospace; color: #4b5563; line-height: 1.8; padding: 0.1rem 0; }
  .report-header .meta-table td:first-child { font-weight: 500; padding-right: 1.5rem; color: #1e1b4b; white-space: nowrap; }
  h1 { font-size: 16pt; font-weight: 700; margin: 2.5rem 0 1rem; color: #1e1b4b; border-bottom: 2px solid #3B82F6; padding-bottom: 0.5rem; }
  h2 { font-size: 12pt; font-weight: 600; margin: 1.5rem 0 0.75rem; color: #1e1b4b; }
  p { margin: 0.5rem 0; }
  strong { font-weight: 600; }
  table { width: 100%; border-collapse: collapse; margin: 0.75rem 0; font-size: 9pt; }
  thead { background: #f0f0ff; }
  th { font-weight: 600; text-align: left; padding: 0.5rem 0.5rem; border-bottom: 2px solid #3B82F6; font-size: 7.5pt; text-transform: uppercase; letter-spacing: 0.05em; color: #3B82F6; white-space: nowrap; }
  td { padding: 0.4rem 0.5rem; border-bottom: 1px solid #e5e7eb; vertical-align: top; }
  tr.pass td { background: #f0fdf4; }
  tr.degraded td { background: #fffbeb; }
  tr.fail td { background: #fef2f2; }
  .r { text-align: right; }
  .c { text-align: center; }
  .mono { font-family: 'IBM Plex Mono', monospace; font-size: 8pt; }
  .nowrap { white-space: nowrap; }
  code { font-family: 'IBM Plex Mono', monospace; font-size: 8.5pt; background: #f0f0ff; padding: 0.1rem 0.3rem; border-radius: 3px; color: #3B82F6; word-break: break-all; }
  .badge { display: inline-block; padding: 0.15rem 0.5rem; border-radius: 4px; font-size: 7.5pt; font-weight: 600; text-transform: uppercase; letter-spacing: 0.05em; }
  .badge.pass { background: #dcfce7; color: #166534; }
  .badge.degraded { background: #fef3c7; color: #92400e; }
  .badge.fail { background: #fee2e2; color: #991b1b; }
  .badge.leader { background: #dbeafe; color: #1e40af; }
  .model-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 1rem; margin: 1rem 0; }
  .model-card { border: 1px solid #e5e7eb; border-radius: 8px; overflow: hidden; }
  .model-card-header { padding: 0.6rem 0.8rem; font-weight: 600; font-size: 9.5pt; display: flex; align-items: center; justify-content: space-between; }
  .model-card-body { padding: 0 0.8rem 0.6rem; }
  .model-card-body table { margin: 0; font-size: 8.5pt; }
  .model-card-body th { font-size: 7pt; padding: 0.3rem 0.4rem; }
  .model-card-body td { padding: 0.3rem 0.4rem; text-align: center; }
  .model-card-notes { padding: 0.4rem 0.8rem 0.6rem; font-size: 8pt; color: #6b7280; border-top: 1px solid #f3f4f6; }
  .cell-pass { background: #f0fdf4; color: #166534; font-weight: 500; }
  .cell-degraded { background: #fffbeb; color: #92400e; }
  .cell-fail { background: #fef2f2; color: #991b1b; }
  .callout { background: #eff6ff; border: 1px solid #bfdbfe; border-radius: 8px; padding: 1rem 1.25rem; margin: 1rem 0; }
  .callout strong { display: block; margin-bottom: 0.25rem; }
  .footer { text-align: center; color: #9ca3af; font-size: 8pt; margin-top: 3rem; padding-top: 1rem; border-top: 1px solid #e5e7eb; }
  a { color: #3B82F6; text-decoration: none; }
  @media print { body { padding: 1.5cm; } }
</style>
</head>
<body>

<div class="report-header">
  <h1>${escapeHtml(title)}</h1>
  <div class="date">${date}</div>
  <table class="meta-table" style="border:none; margin:0;">
    <tr><td>Product</td><td>Pistachio v${first.version}</td></tr>
    <tr><td>Gateway</td><td>${escapeHtml(first.config.url)}</td></tr>
    <tr><td>Provider</td><td>${escapeHtml(providers.join(", "))}</td></tr>
    <tr><td>Generated from</td><td>pistachio benchmark --output (structured JSON)</td></tr>
    <tr><td>Prepared by</td><td>DRM3 Labs Corp.</td></tr>
  </table>
</div>

<h1>1. Aggregate Results</h1>

${generateAggregateTable(reports)}

<p><em>Each row is one benchmark run. <strong>Max Output Tokens</strong> = the <code>max_tokens</code> value sent to the provider, controlling maximum completion (output) length. Prompt tokens are determined by the input prompt and are separate. Avg Prompt and Avg Completion show the actual token counts observed per successful request.</em></p>

<h1>2. Per-Model Breakdown</h1>

${perTestModels}

<h1>3. Test Configuration</h1>

<h2>Commands Used</h2>

<table>
  <thead><tr><th>max_tokens</th><th>Command</th></tr></thead>
  <tbody>
${commandRows}
  </tbody>
</table>

<h2>Claims (first test)</h2>

<table>
  <thead><tr><th>Model</th><th>Claim ID</th><th>Session ID</th><th>Provider</th></tr></thead>
  <tbody>
${claimRows}  </tbody>
</table>

<h2>Prompts</h2>

<table>
  <thead><tr><th class="r">#</th><th>Prompt (truncated)</th></tr></thead>
  <tbody>
${promptRows}  </tbody>
</table>

<div class="callout">
  <strong>Reproducing these tests</strong>
  Install Pistachio, then run any command from the table above. The <code>--output</code> flag writes structured JSON that can regenerate this report: <code>npx tsx scripts/generate-report.ts results.json > report.html</code>
</div>

<h1>4. Contact</h1>

<p>This report was produced by DRM3 Labs Corp. For questions about methodology, raw data, or to coordinate follow-up testing, contact <a href="mailto:support@drm3.io">support@drm3.io</a>.</p>

<div class="footer">
  DRM3 Labs Corp. - ${escapeHtml(title)} - ${date}<br>
  Generated from pistachio benchmark v${first.version} JSON output
</div>

</body>
</html>`;
}

// ── Main ────────────────────────────────────────────────────────────────────

const args = process.argv.slice(2);
const jsonFiles: string[] = [];
let title = "Morpheus Provider Throughput Report";

for (let i = 0; i < args.length; i++) {
  if (args[i] === "--title" && i + 1 < args.length) {
    title = args[++i];
  } else {
    jsonFiles.push(args[i]);
  }
}

if (jsonFiles.length === 0) {
  console.error("Usage: npx tsx scripts/generate-report.ts <results.json> [results2.json ...] [--title 'Title']");
  process.exit(1);
}

const reports: BenchmarkReport[] = jsonFiles.map(f => JSON.parse(readFileSync(f, "utf-8")));
reports.sort((a, b) => a.config.max_tokens - b.config.max_tokens);

process.stdout.write(generateReport(reports, title));

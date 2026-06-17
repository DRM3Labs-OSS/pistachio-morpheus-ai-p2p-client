#!/usr/bin/env bun
/**
 * Pistachio Model Report Generator
 *
 * Generates an HTML report comparing advertised vs verified model capabilities.
 * Perfect for sharing with Morpheus team for documentation updates.
 *
 * Run: bun run report
 * Output: Opens report in browser, can print to PDF
 */

import { readFileSync, writeFileSync, existsSync } from 'fs';
import { join } from 'path';

const CATALOG_PATH = join(import.meta.dir, '..', 'catalogs', 'mor-gateway.json');
const OUTPUT_PATH = join(import.meta.dir, '..', 'report.html');

interface Model {
  id: string;
  displayName: string;
  status: string;
  lanes: number;
  note: string;
  lastVerified: string;
  contextWindow: number;
  maxOutput: number;
  capabilities: string[];
  modes: string[];
  contextTier: string;
  speedTier: string;
  hidden?: boolean;
  testResults?: {
    date: string;
    requests: number;
    successes: number;
    failures: number;
    successRate: number;
    avgLatencyMs: number;
    testedContext?: number;
  };
}

interface Catalog {
  provider: string;
  version: string;
  lastUpdated: string;
  models: Model[];
}

function getReliabilityTier(status: string, testResults?: { successRate: number }): string {
  if (status === 'broken') return 'broken';
  if (!testResults) return 'untested';
  const rate = testResults.successRate;
  if (status === 'degraded' || rate < 50) return 'poor';
  if (rate >= 90) return 'solid';
  if (rate >= 50) return 'moderate';
  return 'poor';
}

function generateReport(catalog: Catalog): string {
  const models = catalog.models.filter(m => !m.hidden);
  const staked = models.filter(m => m.lanes > 0);
  const unstaked = models.filter(m => m.lanes === 0);
  const healthy = models.filter(m => m.status === 'healthy');
  const degraded = models.filter(m => m.status === 'degraded');
  const broken = catalog.models.filter(m => m.status === 'broken');
  const unknown = models.filter(m => m.status === 'unknown');

  const contextVerified = models.filter(m => m.testResults?.testedContext);
  const full128K = models.filter(m => m.testResults?.testedContext === 128000);

  return `<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <title>Pistachio Model Report</title>
  <style>
    * { box-sizing: border-box; margin: 0; padding: 0; }
    body {
      font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
      background: #1a1a1a;
      color: #e5e5e5;
      padding: 2rem;
      line-height: 1.6;
    }
    .container { max-width: 1200px; margin: 0 auto; }
    h1 { font-size: 2rem; margin-bottom: 0.5rem; color: #15803d; }
    h2 { font-size: 1.5rem; margin: 2rem 0 1rem; color: #fff; border-bottom: 1px solid #333; padding-bottom: 0.5rem; }
    h3 { font-size: 1.1rem; margin: 1.5rem 0 0.5rem; color: #a3a3a3; }
    .subtitle { color: #737373; font-size: 0.9rem; margin-bottom: 2rem; }
    .stats { display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 1rem; margin-bottom: 2rem; }
    .stat { background: #262626; padding: 1rem; border-radius: 8px; text-align: center; }
    .stat-value { font-size: 2rem; font-weight: bold; color: #15803d; }
    .stat-label { color: #737373; font-size: 0.8rem; text-transform: uppercase; }
    table { width: 100%; border-collapse: collapse; margin: 1rem 0; font-size: 0.85rem; }
    th { text-align: left; padding: 0.75rem; background: #262626; color: #a3a3a3; font-weight: 500; }
    td { padding: 0.75rem; border-bottom: 1px solid #333; }
    tr:hover { background: #262626; }
    .status-healthy { color: #15803d; }
    .status-degraded { color: #eab308; }
    .status-broken { color: #ef4444; }
    .status-unknown { color: #737373; }
    .tag { display: inline-block; padding: 0.15rem 0.5rem; border-radius: 4px; font-size: 0.75rem; margin: 0.1rem; }
    .tag-cap { background: #1e3a5f; color: #60a5fa; }
    .tag-web { background: #1e4620; color: #4ade80; }
    .verified { color: #15803d; }
    .unverified { color: #737373; }
    .findings { background: #262626; padding: 1.5rem; border-radius: 8px; margin: 1rem 0; }
    .finding { margin: 0.75rem 0; padding-left: 1rem; border-left: 3px solid #15803d; }
    .finding.warning { border-color: #eab308; }
    .finding.error { border-color: #ef4444; }
    .footer { margin-top: 3rem; padding-top: 1rem; border-top: 1px solid #333; color: #525252; font-size: 0.8rem; }
    @media print {
      body { background: white; color: black; }
      .stat { border: 1px solid #ddd; }
      th { background: #f5f5f5; }
      td { border-bottom: 1px solid #ddd; }
    }
  </style>
</head>
<body>
  <div class="container">
    <h1>Pistachio Model Report</h1>
    <p class="subtitle">
      Generated: ${new Date().toISOString().split('T')[0]} |
      Catalog v${catalog.version} |
      Last Updated: ${catalog.lastUpdated.split('T')[0]}
    </p>

    <div class="stats">
      <div class="stat">
        <div class="stat-value">${models.length}</div>
        <div class="stat-label">Total Models</div>
      </div>
      <div class="stat">
        <div class="stat-value">${staked.length}</div>
        <div class="stat-label">Staked</div>
      </div>
      <div class="stat">
        <div class="stat-value">${unstaked.length}</div>
        <div class="stat-label">Not Staked</div>
      </div>
      <div class="stat">
        <div class="stat-value">${contextVerified.length}</div>
        <div class="stat-label">Context Verified</div>
      </div>
      <div class="stat">
        <div class="stat-value">${full128K.length}</div>
        <div class="stat-label">True 128K</div>
      </div>
    </div>

    <h2>Key Findings</h2>
    <div class="findings">
      ${full128K.length > 0 ? `<div class="finding">
        <strong>True 128K Context:</strong> ${full128K.map(m => m.displayName).join(', ')}
      </div>` : ''}
      ${models.filter(m => m.testResults?.testedContext && m.testResults.testedContext < 128000).length > 0 ? `<div class="finding warning">
        <strong>Limited Context (Advertised 128K, Actual 64K):</strong>
        ${models.filter(m => m.testResults?.testedContext && m.testResults.testedContext < 128000).map(m => m.displayName).join(', ')}
      </div>` : ''}
      ${broken.length > 0 ? `<div class="finding error">
        <strong>Broken Models (Provider Issues):</strong> ${broken.map(m => m.displayName).join(', ')}
      </div>` : ''}
      ${degraded.length > 0 ? `<div class="finding warning">
        <strong>Degraded Models (Low Success Rate):</strong> ${degraded.map(m => m.displayName).join(', ')}
      </div>` : ''}
      ${unstaked.filter(m => m.status !== 'broken').length > 0 ? `<div class="finding">
        <strong>Awaiting Staking (${unstaked.filter(m => m.status !== 'broken').length} models):</strong>
        Need MOR stake to test these models.
      </div>` : ''}
    </div>

    <h2>Staked Models (${staked.length})</h2>
    <table>
      <thead>
        <tr>
          <th>Model</th>
          <th>Lanes</th>
          <th>Context</th>
          <th>Verified</th>
          <th>Reliability</th>
          <th>Latency</th>
          <th>Capabilities</th>
        </tr>
      </thead>
      <tbody>
        ${staked.map(m => {
          const tier = getReliabilityTier(m.status, m.testResults);
          const tierClass = tier === 'solid' ? 'status-healthy' : tier === 'moderate' ? 'status-degraded' : tier === 'poor' ? 'status-degraded' : 'status-unknown';
          return `<tr>
            <td><strong>${m.displayName}</strong></td>
            <td>${m.lanes}</td>
            <td>${(m.contextWindow / 1000).toFixed(0)}K</td>
            <td class="${m.testResults?.testedContext ? 'verified' : 'unverified'}">
              ${m.testResults?.testedContext ? `${(m.testResults.testedContext / 1000).toFixed(0)}K ✓` : '—'}
            </td>
            <td class="${tierClass}">${tier} ${m.testResults ? `(${m.testResults.successRate}%)` : ''}</td>
            <td>${m.testResults?.avgLatencyMs ? `${m.testResults.avgLatencyMs}ms` : '—'}</td>
            <td>${m.capabilities.map(c => `<span class="tag ${c === 'web_search' ? 'tag-web' : 'tag-cap'}">${c.replace('_', ' ')}</span>`).join('')}</td>
          </tr>`;
        }).join('')}
      </tbody>
    </table>

    <h2>Not Staked (${unstaked.filter(m => m.status !== 'broken').length})</h2>
    <p style="color: #737373; margin-bottom: 1rem;">These models are listed by Morpheus but require MOR stake to test.</p>
    <table>
      <thead>
        <tr>
          <th>Model</th>
          <th>Reported Context</th>
          <th>Speed Tier</th>
          <th>Capabilities</th>
        </tr>
      </thead>
      <tbody>
        ${unstaked.filter(m => m.status !== 'broken').map(m => `<tr>
          <td>${m.displayName}</td>
          <td>${(m.contextWindow / 1000).toFixed(0)}K</td>
          <td>${m.speedTier}</td>
          <td>${m.capabilities.map(c => `<span class="tag ${c === 'web_search' ? 'tag-web' : 'tag-cap'}">${c.replace('_', ' ')}</span>`).join('')}</td>
        </tr>`).join('')}
      </tbody>
    </table>

    ${broken.length > 0 ? `
    <h2>Broken Models (${broken.length})</h2>
    <table>
      <thead>
        <tr>
          <th>Model</th>
          <th>Issue</th>
          <th>Last Verified</th>
        </tr>
      </thead>
      <tbody>
        ${broken.map(m => `<tr>
          <td class="status-broken">${m.displayName}</td>
          <td>${m.note}</td>
          <td>${m.lastVerified.split('T')[0]}</td>
        </tr>`).join('')}
      </tbody>
    </table>
    ` : ''}

    <div class="footer">
      <p>Report generated by DRM3 Model Catalog Tools</p>
      <p>Data source: ${catalog.provider} catalog v${catalog.version}</p>
    </div>
  </div>
</body>
</html>`;
}

async function main() {
  console.log('Pistachio Model Report Generator');
  console.log('===================================\n');

  if (!existsSync(CATALOG_PATH)) {
    console.error('Catalog not found:', CATALOG_PATH);
    process.exit(1);
  }

  const catalog: Catalog = JSON.parse(readFileSync(CATALOG_PATH, 'utf-8'));
  console.log(`Loaded catalog v${catalog.version} with ${catalog.models.length} models`);

  const html = generateReport(catalog);
  writeFileSync(OUTPUT_PATH, html);
  console.log(`\nReport generated: ${OUTPUT_PATH}`);
  console.log('\nTo view: open report.html');
  console.log('To PDF:  Print from browser (Cmd+P / Ctrl+P)');
}

main().catch(err => {
  console.error('Error:', err);
  process.exit(1);
});

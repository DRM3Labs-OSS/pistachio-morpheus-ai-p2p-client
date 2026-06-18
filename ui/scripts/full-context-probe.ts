#!/usr/bin/env npx tsx
/**
 * Full Context Probe - Tests every model's actual context window
 *
 * Run: npx tsx scripts/full-context-probe.ts
 */

import { readFileSync } from 'fs';
import { join, dirname } from 'path';
import { fileURLToPath } from 'url';

const __dirname = dirname(fileURLToPath(import.meta.url));
const CATALOG_PATH = join(__dirname, '../../model-catalog/catalogs/morpheus-models.json');

const API_BASE = process.env.API_URL || 'http://localhost:8083';
const CONTEXT_SIZES = [4000, 8000, 16000, 32000, 64000, 128000];

interface Model {
  id: string;
  displayName: string;
  contextWindow: number;
  lanes?: number;
  status: string;
  hidden?: boolean;
}

interface ProbeResult {
  modelId: string;
  displayName: string;
  reportedContext: number;
  maxVerified: number;
  results: {
    size: number;
    sizeK: string;
    passed: boolean;
    latencyMs?: number;
    error?: string;
  }[];
  testedAt: string;
}

function generateContextProbePrompt(targetTokens: number): string {
  const sentence = "The quick brown fox jumps over the lazy dog number ";
  const tokensPerSentence = 12;
  const sentencesNeeded = Math.ceil(targetTokens / tokensPerSentence);

  const parts: string[] = [];
  for (let i = 0; i < sentencesNeeded; i++) {
    parts.push(sentence + i + ". ");
  }

  return `You are given a large text. Count approximately how many sentences are in the following text and respond with just the number:\n\n${parts.join('')}`;
}

async function getModels(): Promise<Model[]> {
  // Read from catalog file
  const catalogData = JSON.parse(readFileSync(CATALOG_PATH, 'utf-8'));
  const catalogModels: Model[] = catalogData.models;

  // Get live session pool from proxy
  const healthRes = await fetch(`${API_BASE}/health`);
  if (!healthRes.ok) throw new Error(`Failed to get health: ${healthRes.status}`);
  const health = await healthRes.json();

  // Create map of live lanes from session pool
  const liveLanes = new Map<string, number>();
  for (const session of health.sessionPoolByModel || []) {
    liveLanes.set(session.model, session.total);
  }

  // Merge catalog with live lane data
  // Include ALL models (including :web), merge with live lane data
  return catalogModels
    .filter(m => !m.hidden)
    .map(m => ({
      ...m,
      lanes: liveLanes.get(m.id) ?? liveLanes.get(normalizeModelId(m.id)) ?? m.lanes ?? 0,
    }));
}

// Normalize model ID for matching
function normalizeModelId(id: string): string {
  return id.toLowerCase().replace(/\s+/g, '-').replace(/-+/g, '-');
}

async function testContextSize(modelId: string, size: number): Promise<{ passed: boolean; latencyMs: number; error?: string }> {
  const prompt = generateContextProbePrompt(size);
  const start = Date.now();

  try {
    const res = await fetch(`${API_BASE}/v1/chat/completions`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        model: modelId,
        messages: [{ role: 'user', content: prompt }],
        max_tokens: 50,
        stream: false,
      }),
    });

    const latencyMs = Date.now() - start;

    if (!res.ok) {
      const text = await res.text();
      return { passed: false, latencyMs, error: `HTTP ${res.status}: ${text.slice(0, 200)}` };
    }

    const data = await res.json();
    if (data.error) {
      return { passed: false, latencyMs, error: data.error };
    }

    // Handle both regular content and reasoning models (which put output in reasoning_content)
    const message = data.choices?.[0]?.message;
    const content = message?.content || message?.reasoning_content;
    if (!content) {
      return { passed: false, latencyMs, error: 'No response content (content and reasoning_content both empty)' };
    }

    return { passed: true, latencyMs };
  } catch (err) {
    const latencyMs = Date.now() - start;
    return { passed: false, latencyMs, error: String(err) };
  }
}

async function probeModel(model: Model): Promise<ProbeResult> {
  console.log(`\n${'='.repeat(60)}`);
  console.log(`PROBING: ${model.displayName} (${model.id})`);
  console.log(`Reported context: ${(model.contextWindow / 1000).toFixed(0)}K | Lanes: ${model.lanes ?? 0} | Status: ${model.status}`);
  console.log('='.repeat(60));

  const results: ProbeResult['results'] = [];
  let maxVerified = 0;

  // Only test sizes up to reported context window
  const sizesToTest = CONTEXT_SIZES.filter(s => s <= model.contextWindow);

  for (const size of sizesToTest) {
    const sizeK = `${(size / 1000).toFixed(0)}K`;
    process.stdout.write(`  ${sizeK.padStart(5)}: `);

    const result = await testContextSize(model.id, size);

    if (result.passed) {
      maxVerified = size;
      console.log(`✓ PASS (${result.latencyMs}ms)`);
      results.push({ size, sizeK, passed: true, latencyMs: result.latencyMs });
    } else {
      console.log(`✗ FAIL - ${result.error?.slice(0, 80)}`);
      results.push({ size, sizeK, passed: false, latencyMs: result.latencyMs, error: result.error });
      break; // Stop on first failure
    }
  }

  const maxVerifiedK = `${(maxVerified / 1000).toFixed(0)}K`;
  const reportedK = `${(model.contextWindow / 1000).toFixed(0)}K`;
  const match = maxVerified >= model.contextWindow ? '✓ VERIFIED' : `⚠ LOWER (${maxVerifiedK} < ${reportedK})`;

  console.log(`\n  RESULT: ${maxVerifiedK} verified ${match}`);

  return {
    modelId: model.id,
    displayName: model.displayName,
    reportedContext: model.contextWindow,
    maxVerified,
    results,
    testedAt: new Date().toISOString(),
  };
}

async function main() {
  console.log('╔════════════════════════════════════════════════════════════╗');
  console.log('║          FULL CONTEXT WINDOW PROBE - ALL MODELS           ║');
  console.log('╚════════════════════════════════════════════════════════════╝');
  console.log(`\nAPI: ${API_BASE}`);
  console.log(`Context sizes: ${CONTEXT_SIZES.map(s => `${s/1000}K`).join(', ')}`);

  // Get all models
  console.log('\nFetching models...');
  const models = await getModels();
  console.log(`Found ${models.length} models`);

  // Filter to models with lanes (staked) and not broken
  const testableModels = models.filter(m =>
    (m.lanes ?? 0) > 0 &&
    m.status !== 'broken'
  );

  console.log(`\nTestable models (staked, not broken): ${testableModels.length}`);
  testableModels.forEach(m => {
    console.log(`  - ${m.displayName} (${m.lanes} lanes, ${(m.contextWindow/1000).toFixed(0)}K context)`);
  });

  // Also list skipped models
  const skippedModels = models.filter(m =>
    (m.lanes ?? 0) === 0 || m.status === 'broken'
  );
  if (skippedModels.length > 0) {
    console.log(`\nSkipping ${skippedModels.length} models (no lanes or broken):`);
    skippedModels.forEach(m => {
      const reason = m.status === 'broken' ? 'broken' : 'no lanes';
      console.log(`  - ${m.displayName} (${reason})`);
    });
  }

  // Probe each model
  const allResults: ProbeResult[] = [];
  const startTime = Date.now();

  for (let i = 0; i < testableModels.length; i++) {
    const model = testableModels[i];
    console.log(`\n[${i + 1}/${testableModels.length}]`);

    try {
      const result = await probeModel(model);
      allResults.push(result);
    } catch (err) {
      console.log(`\n  ERROR: ${err}`);
      allResults.push({
        modelId: model.id,
        displayName: model.displayName,
        reportedContext: model.contextWindow,
        maxVerified: 0,
        results: [{ size: 0, sizeK: '0K', passed: false, error: String(err) }],
        testedAt: new Date().toISOString(),
      });
    }
  }

  const totalTime = ((Date.now() - startTime) / 1000).toFixed(1);

  // Summary
  console.log('\n\n' + '═'.repeat(60));
  console.log('SUMMARY');
  console.log('═'.repeat(60));
  console.log(`Total time: ${totalTime}s`);
  console.log(`Models tested: ${allResults.length}`);

  // Results table
  console.log('\n┌─────────────────────────────────┬──────────┬──────────┬────────┐');
  console.log('│ Model                           │ Reported │ Verified │ Status │');
  console.log('├─────────────────────────────────┼──────────┼──────────┼────────┤');

  for (const r of allResults) {
    const name = r.displayName.slice(0, 31).padEnd(31);
    const reported = `${(r.reportedContext / 1000).toFixed(0)}K`.padStart(8);
    const verified = `${(r.maxVerified / 1000).toFixed(0)}K`.padStart(8);
    const status = r.maxVerified >= r.reportedContext ? '  ✓   ' :
                   r.maxVerified > 0 ? '  ⚠   ' : '  ✗   ';
    console.log(`│ ${name} │ ${reported} │ ${verified} │${status}│`);
  }

  console.log('└─────────────────────────────────┴──────────┴──────────┴────────┘');

  // Stats
  const fullMatch = allResults.filter(r => r.maxVerified >= r.reportedContext).length;
  const partial = allResults.filter(r => r.maxVerified > 0 && r.maxVerified < r.reportedContext).length;
  const failed = allResults.filter(r => r.maxVerified === 0).length;

  console.log(`\n✓ Full context verified: ${fullMatch}`);
  console.log(`⚠ Partial context: ${partial}`);
  console.log(`✗ Failed to test: ${failed}`);

  // Output JSON for clipboard/catalog update
  console.log('\n\n' + '═'.repeat(60));
  console.log('JSON OUTPUT (copy for catalog update)');
  console.log('═'.repeat(60));
  console.log(JSON.stringify({
    probeDate: new Date().toISOString(),
    apiUrl: API_BASE,
    totalModels: allResults.length,
    summary: { fullMatch, partial, failed },
    results: allResults,
  }, null, 2));
}

main().catch(err => {
  console.error('Fatal error:', err);
  process.exit(1);
});

/**
 * Load test directly against the Lumerin proxy
 * This bypasses the Rust SDK to test infrastructure directly
 */

const PROXY_URL = 'http://localhost:8083/v1';
const AUTH = Buffer.from('admin:CVHSjSJ9niO0hHOvxfm0WtKZoRrE3GQ0').toString('base64');
const CONCURRENCY = parseInt(process.env.CONCURRENCY || '60', 10);
const DURATION_MS = parseInt(process.env.DURATION_MS || '120000', 10);
const MODELS = ['llama-3.3-70b', 'mistral-31-24b', 'glm-4.7-flash', 'hermes-4-14b'];

interface TestResult {
  success: boolean;
  model: string;
  latencyMs: number;
  error?: string;
  tokensGenerated?: number;
}

const prompts = [
  "What is 2+2? Answer with just the number.",
  "Say hello in one word.",
  "Name one color.",
  "Count to 3.",
  "What day comes after Monday?",
];

let activeConcurrency = 0;
let peakConcurrency = 0;
const results: TestResult[] = [];

async function makeRequest(model: string): Promise<TestResult> {
  const prompt = prompts[Math.floor(Math.random() * prompts.length)];
  const startTime = Date.now();

  activeConcurrency++;
  if (activeConcurrency > peakConcurrency) {
    peakConcurrency = activeConcurrency;
  }

  try {
    const response = await fetch(`${PROXY_URL}/chat/completions`, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        'Authorization': `Basic ${AUTH}`,
      },
      body: JSON.stringify({
        model,
        messages: [{ role: 'user', content: prompt }],
        max_tokens: 50,
      }),
    });

    const latencyMs = Date.now() - startTime;

    if (!response.ok) {
      const error = await response.text();
      activeConcurrency--;
      return { success: false, model, latencyMs, error: `HTTP ${response.status}: ${error}` };
    }

    const data = await response.json();
    activeConcurrency--;

    const tokens = data.usage?.total_tokens || 0;
    return { success: true, model, latencyMs, tokensGenerated: tokens };
  } catch (err) {
    activeConcurrency--;
    return {
      success: false,
      model,
      latencyMs: Date.now() - startTime,
      error: String(err)
    };
  }
}

function percentile(arr: number[], p: number): number {
  const sorted = [...arr].sort((a, b) => a - b);
  const idx = Math.ceil((p / 100) * sorted.length) - 1;
  return sorted[Math.max(0, idx)];
}

async function runLoadTest() {
  console.log(`\n${'='.repeat(60)}`);
  console.log('Direct Proxy Load Test');
  console.log('='.repeat(60));
  console.log(`Proxy: ${PROXY_URL}`);
  console.log(`Concurrency: ${CONCURRENCY}`);
  console.log(`Duration: ${DURATION_MS / 1000}s`);
  console.log(`Models: ${MODELS.join(', ')}`);
  console.log('='.repeat(60) + '\n');

  // Check proxy health first
  try {
    const healthRes = await fetch(`${PROXY_URL}/models`, {
      headers: { 'Authorization': `Basic ${AUTH}` },
    });
    const models = await healthRes.json();
    console.log(`Models available: ${models.data?.length || 0}`);
  } catch (err) {
    console.error('Proxy not reachable:', err);
    process.exit(1);
  }

  console.log('\nStarting load test...\n');

  const startTime = Date.now();
  const endTime = startTime + DURATION_MS;

  let lastProgressTime = startTime;
  let lastRequestCount = 0;

  // Launch concurrent workers
  const workers: Promise<void>[] = [];

  for (let i = 0; i < CONCURRENCY; i++) {
    workers.push((async () => {
      while (Date.now() < endTime) {
        const model = MODELS[Math.floor(Math.random() * MODELS.length)];
        const result = await makeRequest(model);
        results.push(result);
      }
    })());
  }

  // Progress reporter
  const progressInterval = setInterval(() => {
    const elapsed = Date.now() - startTime;
    const remaining = Math.max(0, endTime - Date.now());
    const currentRequests = results.length;
    const recentRps = (currentRequests - lastRequestCount) / ((Date.now() - lastProgressTime) / 1000);
    const successCount = results.filter(r => r.success).length;
    const successRate = currentRequests > 0 ? (successCount / currentRequests * 100).toFixed(1) : '0.0';

    console.log(
      `[${Math.round(elapsed/1000)}s] ` +
      `Requests: ${currentRequests} | ` +
      `Success: ${successRate}% | ` +
      `Active: ${activeConcurrency} | ` +
      `RPS: ${recentRps.toFixed(1)} | ` +
      `Remaining: ${Math.round(remaining/1000)}s`
    );

    lastProgressTime = Date.now();
    lastRequestCount = currentRequests;
  }, 5000);

  await Promise.all(workers);
  clearInterval(progressInterval);

  const actualDuration = Date.now() - startTime;

  const successful = results.filter(r => r.success);
  const failed = results.filter(r => !r.success);
  const latencies = successful.map(r => r.latencyMs);
  const totalTokens = successful.reduce((sum, r) => sum + (r.tokensGenerated || 0), 0);
  const successRate = results.length > 0 ? successful.length / results.length : 0;

  const errorCounts: Record<string, number> = {};
  for (const r of failed) {
    const key = r.error?.slice(0, 80) || 'Unknown';
    errorCounts[key] = (errorCounts[key] || 0) + 1;
  }

  const modelStats: Record<string, { success: number; failed: number; avgLatency: number }> = {};
  for (const model of MODELS) {
    const modelResults = results.filter(r => r.model === model);
    const modelSuccess = modelResults.filter(r => r.success);
    const modelFailed = modelResults.filter(r => !r.success);
    modelStats[model] = {
      success: modelSuccess.length,
      failed: modelFailed.length,
      avgLatency: modelSuccess.length > 0
        ? Math.round(modelSuccess.reduce((s, r) => s + r.latencyMs, 0) / modelSuccess.length)
        : 0,
    };
  }

  console.log('\n' + '='.repeat(60));
  console.log('LOAD TEST RESULTS');
  console.log('='.repeat(60));
  console.log(`Duration:          ${(actualDuration / 1000).toFixed(1)}s`);
  console.log(`Total Requests:    ${results.length}`);
  console.log(`Successful:        ${successful.length}`);
  console.log(`Failed:            ${failed.length}`);
  console.log(`Success Rate:      ${(successRate * 100).toFixed(2)}%`);
  console.log(`Requests/sec:      ${(results.length / (actualDuration / 1000)).toFixed(2)}`);
  console.log(`Peak Concurrency:  ${peakConcurrency}`);
  console.log();
  console.log('LATENCY (successful requests):');
  console.log(`  Average:         ${latencies.length > 0 ? Math.round(latencies.reduce((a, b) => a + b, 0) / latencies.length) : 0}ms`);
  console.log(`  P50:             ${latencies.length > 0 ? percentile(latencies, 50) : 0}ms`);
  console.log(`  P95:             ${latencies.length > 0 ? percentile(latencies, 95) : 0}ms`);
  console.log(`  P99:             ${latencies.length > 0 ? percentile(latencies, 99) : 0}ms`);
  console.log();
  console.log('TOKENS:');
  console.log(`  Total Generated: ${totalTokens}`);
  console.log(`  Tokens/sec:      ${(totalTokens / (actualDuration / 1000)).toFixed(2)}`);
  console.log();
  console.log('MODEL BREAKDOWN:');
  for (const [model, stat] of Object.entries(modelStats)) {
    const total = stat.success + stat.failed;
    if (total > 0) {
      const rate = (stat.success / total * 100).toFixed(1);
      console.log(`  ${model}: ${stat.success}/${total} (${rate}%) avg=${stat.avgLatency}ms`);
    }
  }

  if (Object.keys(errorCounts).length > 0) {
    console.log();
    console.log('ERRORS:');
    for (const [err, count] of Object.entries(errorCounts)) {
      console.log(`  ${count}x: ${err}`);
    }
  }

  console.log('='.repeat(60));

  const targetSuccessRate = 0.95;
  if (successRate >= targetSuccessRate) {
    console.log(`\nPASS: Success rate ${(successRate * 100).toFixed(2)}% >= ${targetSuccessRate * 100}%`);
    process.exit(0);
  } else {
    console.log(`\nFAIL: Success rate ${(successRate * 100).toFixed(2)}% < ${targetSuccessRate * 100}%`);
    process.exit(1);
  }
}

runLoadTest().catch(err => {
  console.error('Load test failed:', err);
  process.exit(1);
});

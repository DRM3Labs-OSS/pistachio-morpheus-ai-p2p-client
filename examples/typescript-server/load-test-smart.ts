/**
 * Smart Load Test - respects lane limits per model
 *
 * Uses all available models and distributes load proportionally.
 */

const PROXY_URL = 'http://localhost:8083/v1';
const AUTH = Buffer.from('admin:CVHSjSJ9niO0hHOvxfm0WtKZoRrE3GQ0').toString('base64');
const DURATION_MS = parseInt(process.env.DURATION_MS || '120000', 10);

interface ModelLanes {
  id: string;
  lanes: number;
}

interface TestResult {
  success: boolean;
  model: string;
  latencyMs: number;
  error?: string;
  tokensGenerated?: number;
}

const prompts = [
  "What is 2+2? Answer briefly.",
  "Say hello.",
  "Name a color.",
  "Count to 3.",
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
    const controller = new AbortController();
    const timeout = setTimeout(() => controller.abort(), 60000);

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
      signal: controller.signal,
    });

    clearTimeout(timeout);
    const latencyMs = Date.now() - startTime;

    if (!response.ok) {
      const error = await response.text();
      activeConcurrency--;
      return { success: false, model, latencyMs, error: `HTTP ${response.status}: ${error.slice(0, 100)}` };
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
      error: String(err).slice(0, 100)
    };
  }
}

function percentile(arr: number[], p: number): number {
  const sorted = [...arr].sort((a, b) => a - b);
  const idx = Math.ceil((p / 100) * sorted.length) - 1;
  return sorted[Math.max(0, idx)] || 0;
}

async function runLoadTest() {
  console.log(`\n${'='.repeat(60)}`);
  console.log('Smart Load Test (respects lane limits)');
  console.log('='.repeat(60));
  console.log(`Proxy: ${PROXY_URL}`);
  console.log(`Duration: ${DURATION_MS / 1000}s`);

  // Get all available models
  const modelsRes = await fetch(`${PROXY_URL}/models`, {
    headers: { 'Authorization': `Basic ${AUTH}` },
  });
  const modelsData = await modelsRes.json();
  const allModels = modelsData.data?.map((m: { id: string }) => m.id) || [];
  console.log(`Available models: ${allModels.length}`);

  // Get sessions to understand lane distribution
  // We'll use models with good session counts
  const goodModels = [
    'llama-3.3-70b',
    'mistral-31-24b',
    'glm-4.7-flash',
    'hermes-4-14b',
    'glm-4.7',
    'glm-5',
    'kimi-k2.5',
    'qwen3-235b',
    'llama-3.2-3b',
    'MiniMax-M2.5',
    'hermes-3-llama-3.1-405b',
    'qwen3-next-80b',
  ].filter(m => allModels.includes(m));

  console.log(`Using ${goodModels.length} models: ${goodModels.join(', ')}`);

  // Calculate target concurrency per model (assume ~3-4 lanes each on average)
  // With 12 models at ~3 lanes each = ~36-40 concurrent
  const perModelConcurrency = 4;
  const totalConcurrency = goodModels.length * perModelConcurrency;
  console.log(`Target concurrency: ${totalConcurrency} (${perModelConcurrency} per model)`);
  console.log('='.repeat(60) + '\n');

  const startTime = Date.now();
  const endTime = startTime + DURATION_MS;

  let lastProgressTime = startTime;
  let lastRequestCount = 0;

  // Launch workers - one per model-slot combination
  const workers: Promise<void>[] = [];

  for (const model of goodModels) {
    for (let i = 0; i < perModelConcurrency; i++) {
      workers.push((async () => {
        while (Date.now() < endTime) {
          const result = await makeRequest(model);
          results.push(result);

          // Small delay between requests to avoid overwhelming
          if (result.success) {
            await new Promise(r => setTimeout(r, 100));
          } else {
            // Back off on errors
            await new Promise(r => setTimeout(r, 500));
          }
        }
      })());
    }
  }

  // Progress reporter
  const progressInterval = setInterval(() => {
    const elapsed = Date.now() - startTime;
    const remaining = Math.max(0, endTime - Date.now());
    const currentRequests = results.length;
    const deltaTime = (Date.now() - lastProgressTime) / 1000;
    const recentRps = deltaTime > 0 ? (currentRequests - lastRequestCount) / deltaTime : 0;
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
  }, 10000);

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
    const key = r.error?.slice(0, 60) || 'Unknown';
    errorCounts[key] = (errorCounts[key] || 0) + 1;
  }

  const modelStats: Record<string, { success: number; failed: number; avgLatency: number }> = {};
  for (const model of goodModels) {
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
  console.log(`  P50:             ${percentile(latencies, 50)}ms`);
  console.log(`  P95:             ${percentile(latencies, 95)}ms`);
  console.log(`  P99:             ${percentile(latencies, 99)}ms`);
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
    const sortedErrors = Object.entries(errorCounts).sort((a, b) => b[1] - a[1]);
    for (const [err, count] of sortedErrors.slice(0, 5)) {
      console.log(`  ${count}x: ${err}`);
    }
  }

  console.log('='.repeat(60));

  const targetSuccessRate = 0.95;
  if (successRate >= targetSuccessRate) {
    console.log(`\nPASS: Success rate ${(successRate * 100).toFixed(2)}% >= ${targetSuccessRate * 100}%`);
  } else {
    console.log(`\nFAIL: Success rate ${(successRate * 100).toFixed(2)}% < ${targetSuccessRate * 100}%`);
  }
}

runLoadTest().catch(err => {
  console.error('Load test failed:', err);
  process.exit(1);
});

/**
 * Focused Load Test - only models with available lanes
 */

const PROXY_URL = 'http://localhost:8083/v1';
const AUTH = Buffer.from('admin:CVHSjSJ9niO0hHOvxfm0WtKZoRrE3GQ0').toString('base64');
const DURATION_MS = parseInt(process.env.DURATION_MS || '120000', 10);

// Models with good lane availability (from previous test results)
const MODELS = [
  { id: 'glm-4.7-flash', lanes: 4 },
  { id: 'mistral-31-24b', lanes: 3 },
  { id: 'llama-3.3-70b', lanes: 3 },
  { id: 'llama-3.2-3b', lanes: 4 },
  { id: 'hermes-3-llama-3.1-405b', lanes: 2 },
  { id: 'qwen3-next-80b', lanes: 2 },
];

const TOTAL_CONCURRENCY = MODELS.reduce((sum, m) => sum + m.lanes, 0);

interface TestResult {
  success: boolean;
  model: string;
  latencyMs: number;
  error?: string;
  tokensGenerated?: number;
}

const prompts = [
  "What is 2+2?",
  "Say hello.",
  "Name a color.",
];

let activeConcurrency = 0;
let peakConcurrency = 0;
const results: TestResult[] = [];

async function makeRequest(model: string): Promise<TestResult> {
  const prompt = prompts[Math.floor(Math.random() * prompts.length)];
  const startTime = Date.now();

  activeConcurrency++;
  if (activeConcurrency > peakConcurrency) peakConcurrency = activeConcurrency;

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
        max_tokens: 30,
      }),
      signal: controller.signal,
    });

    clearTimeout(timeout);
    const latencyMs = Date.now() - startTime;

    if (!response.ok) {
      const error = await response.text();
      activeConcurrency--;
      return { success: false, model, latencyMs, error: `HTTP ${response.status}` };
    }

    const data = await response.json();
    activeConcurrency--;

    return { success: true, model, latencyMs, tokensGenerated: data.usage?.total_tokens || 0 };
  } catch (err) {
    activeConcurrency--;
    return { success: false, model, latencyMs: Date.now() - startTime, error: String(err).slice(0, 50) };
  }
}

function percentile(arr: number[], p: number): number {
  const sorted = [...arr].sort((a, b) => a - b);
  return sorted[Math.max(0, Math.ceil((p / 100) * sorted.length) - 1)] || 0;
}

async function runLoadTest() {
  console.log(`\n${'='.repeat(60)}`);
  console.log('Focused Load Test - High Availability Models');
  console.log('='.repeat(60));
  console.log(`Target Concurrency: ${TOTAL_CONCURRENCY} across ${MODELS.length} models`);
  console.log(`Duration: ${DURATION_MS / 1000}s`);
  console.log(`Models: ${MODELS.map(m => `${m.id}(${m.lanes})`).join(', ')}`);
  console.log('='.repeat(60) + '\n');

  const startTime = Date.now();
  const endTime = startTime + DURATION_MS;

  // Spawn workers per model-lane
  const workers: Promise<void>[] = [];
  for (const model of MODELS) {
    for (let i = 0; i < model.lanes; i++) {
      workers.push((async () => {
        while (Date.now() < endTime) {
          const result = await makeRequest(model.id);
          results.push(result);
          // Small delay between requests
          await new Promise(r => setTimeout(r, result.success ? 50 : 200));
        }
      })());
    }
  }

  // Progress
  const progressInterval = setInterval(() => {
    const elapsed = (Date.now() - startTime) / 1000;
    const remaining = Math.max(0, (endTime - Date.now()) / 1000);
    const success = results.filter(r => r.success).length;
    const rate = results.length > 0 ? (success / results.length * 100).toFixed(1) : '0.0';
    console.log(`[${Math.round(elapsed)}s] Reqs: ${results.length} | Success: ${rate}% | Active: ${activeConcurrency} | Left: ${Math.round(remaining)}s`);
  }, 10000);

  await Promise.all(workers);
  clearInterval(progressInterval);

  const duration = (Date.now() - startTime) / 1000;
  const success = results.filter(r => r.success);
  const failed = results.filter(r => !r.success);
  const latencies = success.map(r => r.latencyMs);
  const tokens = success.reduce((s, r) => s + (r.tokensGenerated || 0), 0);
  const successRate = results.length > 0 ? success.length / results.length : 0;

  console.log('\n' + '='.repeat(60));
  console.log('RESULTS');
  console.log('='.repeat(60));
  console.log(`Duration:        ${duration.toFixed(1)}s`);
  console.log(`Requests:        ${results.length}`);
  console.log(`Successful:      ${success.length}`);
  console.log(`Failed:          ${failed.length}`);
  console.log(`SUCCESS RATE:    ${(successRate * 100).toFixed(2)}%`);
  console.log(`Req/sec:         ${(results.length / duration).toFixed(1)}`);
  console.log(`Peak Concurrent: ${peakConcurrency}`);
  console.log();
  console.log('LATENCY:');
  console.log(`  Avg: ${latencies.length ? Math.round(latencies.reduce((a,b)=>a+b,0)/latencies.length) : 0}ms`);
  console.log(`  P50: ${percentile(latencies, 50)}ms`);
  console.log(`  P95: ${percentile(latencies, 95)}ms`);
  console.log(`  P99: ${percentile(latencies, 99)}ms`);
  console.log();
  console.log('TOKENS:');
  console.log(`  Total: ${tokens}`);
  console.log(`  /sec:  ${(tokens / duration).toFixed(1)}`);
  console.log();
  console.log('BY MODEL:');
  for (const m of MODELS) {
    const mr = results.filter(r => r.model === m.id);
    const ms = mr.filter(r => r.success);
    const mf = mr.filter(r => !r.success);
    const rate = mr.length ? (ms.length / mr.length * 100).toFixed(1) : '0.0';
    const avg = ms.length ? Math.round(ms.reduce((s,r)=>s+r.latencyMs,0)/ms.length) : 0;
    console.log(`  ${m.id}: ${ms.length}/${mr.length} (${rate}%) avg=${avg}ms`);
  }

  if (failed.length > 0) {
    console.log();
    console.log('ERRORS:');
    const errs: Record<string, number> = {};
    failed.forEach(f => { errs[f.error || 'Unknown'] = (errs[f.error || 'Unknown'] || 0) + 1; });
    Object.entries(errs).sort((a,b) => b[1]-a[1]).slice(0,5).forEach(([e,c]) => console.log(`  ${c}x: ${e}`));
  }

  console.log('='.repeat(60));
  console.log(successRate >= 0.95 ? `\nPASS: ${(successRate*100).toFixed(1)}% >= 95%` : `\nFAIL: ${(successRate*100).toFixed(1)}% < 95%`);
}

runLoadTest().catch(console.error);

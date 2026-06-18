#!/usr/bin/env npx tsx
/**
 * Pistachio throughput test — claim lanes, hammer, report.
 *
 * Usage:
 *   PISTACHIO_API_KEY=pst_xxx npx tsx scripts/throughput-test.ts [options]
 *
 * Options:
 *   --base-url URL        Gateway URL (default: http://localhost:19377, or set PISTACHIO_BASE_URL)
 *   --duration SECS       Test duration per model (default: 60)
 *   --models MODEL,...    Comma-separated model list (default: auto-detect)
 *   --max-models N        Max models to test (default: 4)
 *   --delay MS            Delay between requests (default: 0)
 *   --max-tokens N        Max output tokens per request (default: 512)
 *   --timeout MS          Per-request timeout in ms (default: 180000)
 */

const BASE_URL =
  getArg("--base-url") || process.env.PISTACHIO_BASE_URL || "http://localhost:19377";
const DURATION_SECS = parseInt(getArg("--duration") || "60", 10);
const MAX_MODELS = parseInt(getArg("--max-models") || "4", 10);
const DELAY_MS = parseInt(getArg("--delay") || "0", 10);
const TIER_MAX_TOKENS = parseInt(getArg("--max-tokens") || "512", 10);
const REQUEST_TIMEOUT_MS = parseInt(getArg("--timeout") || "180000", 10);
const API_KEY = process.env.PISTACHIO_API_KEY;

if (!API_KEY) {
  console.error("PISTACHIO_API_KEY required");
  process.exit(1);
}

interface ModelStats {
  model: string;
  provider: string;
  sessionId: string;
  claimId: string;
  requests: number;
  successes: number;
  failures: number;
  latencies: number[];
  promptTokens: number;
  completionTokens: number;
  errors: string[];
  startedAt: number;
  endedAt: number;
}

// ── Tiered prompts ──────────────────────────────────────────────────
// tiny   → ~296 tok avg (baseline, proven at 96%)
// medium → ~500-700 tok target (creep toward real workloads)
// large  → ~700-950 tok target (probe suspected Lumerin ~1K cap)
// xlarge → ~1100-1300 tok target (25% above large, push past 1K boundary)

const TIER_CONFIG: Record<string, { maxTokens: number; prompts: Array<{ role: "user"; content: string }> }> = {
  tiny: {
    maxTokens: 256,
    prompts: [
      { role: "user", content: "What is the capital of France? Answer in one word." },
      { role: "user", content: "Explain quantum computing in exactly three sentences." },
      { role: "user", content: 'Return a JSON object with keys "color", "number", "animal" and random values.' },
    ],
  },
  medium: {
    maxTokens: 512,
    prompts: [
      {
        role: "user",
        content: `You are a technical writer. Explain the difference between symmetric and asymmetric encryption. Cover how each works, when to use each, and give one real-world example of each. Use clear language suitable for a developer who understands networking but not cryptography. Keep your response to 3-4 paragraphs.`,
      },
      {
        role: "user",
        content: `Write a Python function called "merge_sorted_lists" that takes two sorted lists of integers and returns a single sorted list without using built-in sort. Include type hints, a one-line docstring, and handle edge cases (empty lists, duplicates). Then write 3 test cases that cover normal, edge, and empty input scenarios.`,
      },
      {
        role: "user",
        content: `Compare three database indexing strategies: B-tree indexes, hash indexes, and bitmap indexes. For each one, explain the data structure, what queries it optimizes, its limitations, and when you would choose it over the others. Format your answer as three sections with a brief conclusion about how to choose between them.`,
      },
    ],
  },
  large: {
    maxTokens: 700,
    prompts: [
      {
        role: "user",
        content: `You are a senior backend engineer reviewing a system design proposal. The proposal is for a rate-limiting service that must handle 50,000 requests per second across 12 API gateway nodes. The current design uses a centralized Redis instance with the token bucket algorithm. Each request does a Lua script call to Redis to check and decrement tokens.

The team is concerned about: (1) Redis becoming a single point of failure, (2) latency overhead of the Redis round-trip on every request, and (3) handling burst traffic that exceeds 2x normal load.

Write a detailed review covering: what works in the current design, what will break at scale, and your recommended alternative architecture. Include specific technology choices and explain the tradeoffs of each recommendation. Address all three concerns explicitly.`,
      },
      {
        role: "user",
        content: `A junior developer on your team submitted the following code review question: "I'm building a REST API that needs to handle file uploads up to 100MB. Users upload documents that get processed asynchronously. Right now I'm accepting the upload in a single POST request, saving to disk, then putting a job on a queue. But large uploads are timing out and I'm worried about memory."

Write a thorough response covering: (1) why the current approach fails for large files, (2) how to implement chunked/multipart uploads correctly, (3) how to handle resume after network failure, (4) a recommended architecture for the async processing pipeline, and (5) error handling and user feedback patterns. Include code pseudocode where helpful.`,
      },
      {
        role: "user",
        content: `Explain the CAP theorem and its practical implications for distributed database design. Start with the theoretical foundation, then walk through three real systems (one CP, one AP, one that attempts tunable consistency) and explain how each makes its tradeoff. For each system, describe a scenario where its tradeoff causes a real user-visible problem and how engineering teams typically mitigate it. Conclude with guidance on how to choose between CP and AP for a new project, considering factors like data sensitivity, user expectations, and operational complexity.`,
      },
    ],
  },
  xlarge: {
    maxTokens: 900,
    prompts: [
      {
        role: "user",
        content: `You are a principal engineer conducting a post-incident review. Yesterday at 14:32 UTC, a cascading failure brought down 3 of 5 microservices in the payment processing pipeline for 47 minutes. The root cause was a database connection pool exhaustion in the order service, which caused timeouts that propagated upstream through the API gateway to the mobile clients.

The system architecture is: mobile app → API gateway (nginx) → order service (Node.js, PostgreSQL) → payment service (Go, Stripe API) → notification service (Python, SQS + SES). Each service has its own database. The order service connection pool is configured for 20 connections with a 5-second timeout. During the incident, a marketing campaign drove 3x normal traffic.

Write the complete post-incident review document. Cover: (1) a detailed timeline of the incident from first alert to full recovery, (2) root cause analysis with contributing factors, (3) what the monitoring gaps were that delayed detection, (4) why the circuit breakers didn't prevent cascade, (5) a detailed remediation plan with short-term fixes (this week), medium-term improvements (this quarter), and long-term architectural changes. For each remediation item, specify the owner (team), priority, and estimated effort. Include specific configuration values, code patterns, and infrastructure changes.`,
      },
      {
        role: "user",
        content: `You are designing a real-time collaborative document editor (like Google Docs) from scratch. The system must support 500 concurrent editors per document, sub-100ms latency for character-level edits, offline editing with automatic conflict resolution when reconnecting, version history with the ability to restore any previous state, and comments/suggestions that track their anchor position as the document changes around them.

Write a comprehensive technical design document covering: (1) the CRDT or OT algorithm choice with detailed justification and pseudocode for the core merge operation, (2) the network protocol for propagating edits (WebSocket message format, batching strategy, compression), (3) server-side architecture including how you handle persistence, presence tracking, and cursor synchronization, (4) the offline editing strategy including how edits queue locally and how conflicts resolve on reconnect, (5) how comment anchors maintain their position through edits using a marker/tombstone approach, and (6) how version history is stored efficiently without duplicating the entire document for every keystroke.`,
      },
      {
        role: "user",
        content: `Compare and contrast four approaches to building a search engine for a 50-million-document corpus where documents range from 500 to 50,000 words each. The four approaches are: (1) Elasticsearch with BM25 scoring, (2) a custom inverted index built on RocksDB with TF-IDF, (3) a vector search system using sentence embeddings with HNSW indexing (Milvus or Pinecone), and (4) a hybrid approach combining keyword search with semantic reranking.

For each approach, provide: the indexing pipeline architecture, estimated index size and build time for 50M documents, query latency characteristics at p50/p95/p99, how you handle multi-field queries (title + body + metadata), how you implement faceted search and filtering, the operational complexity (cluster management, rebalancing, backup), and the total infrastructure cost estimate for a system handling 1000 queries per second. Then provide a detailed comparison matrix and a specific recommendation for three different use cases: an e-commerce product search, a legal document discovery system, and a developer documentation search.`,
      },
    ],
  },
};

const PROMPT_SET = TIER_MAX_TOKENS <= 300 ? "tiny" : TIER_MAX_TOKENS <= 600 ? "medium" : TIER_MAX_TOKENS <= 800 ? "large" : "xlarge";
const PROMPTS = TIER_CONFIG[PROMPT_SET].prompts;

async function apiFetch(path: string, init?: RequestInit) {
  return fetch(`${BASE_URL}${path}`, {
    ...init,
    headers: {
      "Content-Type": "application/json",
      Authorization: `Bearer ${API_KEY}`,
      ...(init?.headers as Record<string, string> | undefined),
    },
  });
}

async function getModels(): Promise<string[]> {
  const explicit = getArg("--models");
  if (explicit) return explicit.split(",");

  const res = await apiFetch("/inference/v1/models");
  if (!res.ok) throw new Error(`Models fetch failed: ${res.status}`);
  const data = (await res.json()) as { data?: Array<{ id: string; lanes: number; lanes_available?: number; sessions?: number }> };
  return (data.data || []).filter((m) => (m.lanes_available ?? m.sessions ?? m.lanes) > 0).map((m) => m.id).slice(0, MAX_MODELS);
}

async function claim(model: string) {
  const res = await apiFetch("/inference/v1/sessions/claim", {
    method: "POST",
    body: JSON.stringify({ model, idle_timeout_secs: 600 }),
  });
  const data = await res.json();
  if ((data as any).error) throw new Error(`Claim ${model}: ${(data as any).message || (data as any).error}`);
  return data as {
    claim_id: string;
    session_id: string;
    model: string;
    provider: string;
    expires_at: number;
  };
}

async function chat(model: string, sessionId: string, prompt: { role: string; content: string }) {
  const start = Date.now();
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), REQUEST_TIMEOUT_MS);
  try {
  const res = await apiFetch("/inference/v1/chat/completions", {
    method: "POST",
    signal: controller.signal,
    body: JSON.stringify({
      model,
      messages: [prompt],
      session_id: sessionId,
      max_tokens: TIER_MAX_TOKENS,
      temperature: 0.3,
    }),
  });
  clearTimeout(timer);
  const latency = Date.now() - start;
  const body = await res.text();
  if (!res.ok) return { ok: false as const, latency, error: body.slice(0, 200), status: res.status };
  try {
    const data = JSON.parse(body);
    return {
      ok: true as const,
      latency,
      promptTokens: data.usage?.prompt_tokens || 0,
      completionTokens: data.usage?.completion_tokens || 0,
      content: data.choices?.[0]?.message?.content?.slice(0, 80) || "",
    };
  } catch {
    return { ok: false as const, latency, error: `JSON parse: ${body.slice(0, 100)}`, status: 200 };
  }
  } catch (e) {
    clearTimeout(timer);
    const latency = Date.now() - start;
    return { ok: false as const, latency, error: (e as Error).message?.slice(0, 200) || "timeout", status: 0 };
  }
}

async function release(claimId: string) {
  await apiFetch("/inference/v1/sessions/release", {
    method: "POST",
    body: JSON.stringify({ claim_id: claimId }),
  });
}

async function hammerModel(model: string, claimInfo: Awaited<ReturnType<typeof claim>>): Promise<ModelStats> {
  const stats: ModelStats = {
    model,
    provider: claimInfo.provider,
    sessionId: claimInfo.session_id,
    claimId: claimInfo.claim_id,
    requests: 0,
    successes: 0,
    failures: 0,
    latencies: [],
    promptTokens: 0,
    completionTokens: 0,
    errors: [],
    startedAt: Date.now(),
    endedAt: 0,
  };

  const deadline = Date.now() + DURATION_SECS * 1000;
  let promptIdx = 0;

  while (Date.now() < deadline) {
    const prompt = PROMPTS[promptIdx % PROMPTS.length];
    promptIdx++;
    stats.requests++;

    const result = await chat(model, claimInfo.session_id, prompt);

    if (result.ok) {
      stats.successes++;
      stats.latencies.push(result.latency);
      stats.promptTokens += result.promptTokens;
      stats.completionTokens += result.completionTokens;
      const totalTok = result.promptTokens + result.completionTokens;
      process.stdout.write(`  ${model}: req #${stats.requests} OK ${result.latency}ms [${totalTok}tok: ${result.promptTokens}p+${result.completionTokens}c] ${result.content.slice(0, 30)}...\n`);
    } else {
      stats.failures++;
      const errKey = `${result.status}: ${result.error.slice(0, 80)}`;
      if (!stats.errors.includes(errKey)) stats.errors.push(errKey);
      process.stdout.write(`  ${model}: req #${stats.requests} FAIL ${result.latency}ms ${result.error.slice(0, 60)}\n`);
    }

    if (DELAY_MS > 0) await new Promise((r) => setTimeout(r, DELAY_MS));
  }

  stats.endedAt = Date.now();
  return stats;
}

function percentile(sorted: number[], p: number): number {
  if (sorted.length === 0) return 0;
  const idx = Math.ceil((p / 100) * sorted.length) - 1;
  return sorted[Math.max(0, idx)];
}

function formatReport(results: ModelStats[]) {
  const totalDuration = Math.max(...results.map((r) => r.endedAt - r.startedAt)) / 1000;

  console.log("\n" + "=".repeat(80));
  console.log("PISTACHIO THROUGHPUT REPORT");
  console.log("=".repeat(80));
  console.log(`Target:    ${BASE_URL}`);
  console.log(`Duration:  ${DURATION_SECS}s configured, ${totalDuration.toFixed(1)}s actual`);
  console.log(`Timeout:   ${REQUEST_TIMEOUT_MS}ms per request`);
  console.log(`Tier:      ${PROMPT_SET} (max_tokens=${TIER_MAX_TOKENS})`);
  console.log(`Models:    ${results.length}`);
  console.log("");

  console.log(
    "Model".padEnd(25) +
      "Reqs".padStart(6) +
      "OK".padStart(5) +
      "Fail".padStart(6) +
      "Rate".padStart(7) +
      "p50ms".padStart(8) +
      "p95ms".padStart(8) +
      "tok/min".padStart(9) +
      "Provider".padStart(14),
  );
  console.log("-".repeat(88));

  for (const r of results) {
    const sorted = [...r.latencies].sort((a, b) => a - b);
    const elapsed = (r.endedAt - r.startedAt) / 60000;
    const tokPerMin = elapsed > 0 ? Math.round((r.promptTokens + r.completionTokens) / elapsed) : 0;
    const successRate = r.requests > 0 ? ((r.successes / r.requests) * 100).toFixed(0) + "%" : "N/A";

    console.log(
      r.model.slice(0, 24).padEnd(25) +
        String(r.requests).padStart(6) +
        String(r.successes).padStart(5) +
        String(r.failures).padStart(6) +
        successRate.padStart(7) +
        String(percentile(sorted, 50)).padStart(8) +
        String(percentile(sorted, 95)).padStart(8) +
        String(tokPerMin).padStart(9) +
        ("  " + r.provider.slice(0, 10) + "..."),
    );
  }

  const totalReqs = results.reduce((s, r) => s + r.requests, 0);
  const totalOK = results.reduce((s, r) => s + r.successes, 0);
  const totalFail = results.reduce((s, r) => s + r.failures, 0);
  const allLatencies = results.flatMap((r) => r.latencies).sort((a, b) => a - b);
  const totalTokens = results.reduce((s, r) => s + r.promptTokens + r.completionTokens, 0);

  console.log("-".repeat(88));
  console.log(
    "TOTAL".padEnd(25) +
      String(totalReqs).padStart(6) +
      String(totalOK).padStart(5) +
      String(totalFail).padStart(6) +
      (totalReqs > 0 ? ((totalOK / totalReqs) * 100).toFixed(0) + "%" : "N/A").padStart(7) +
      String(percentile(allLatencies, 50)).padStart(8) +
      String(percentile(allLatencies, 95)).padStart(8) +
      String(Math.round(totalTokens / (totalDuration / 60))).padStart(9),
  );

  const totalPromptTokens = results.reduce((s, r) => s + r.promptTokens, 0);
  const totalCompletionTokens = results.reduce((s, r) => s + r.completionTokens, 0);
  const avgTokPerReq = totalOK > 0 ? Math.round(totalTokens / totalOK) : 0;
  console.log(`\n  Tokens: ${totalPromptTokens} prompt + ${totalCompletionTokens} completion = ${totalTokens} total`);
  const targetRange = { tiny: "~296", medium: "500-700", large: "700-950", xlarge: "1100-1300" }[PROMPT_SET] || "unknown";
  console.log(`  Avg tokens/request: ${avgTokPerReq} (target: ${targetRange})`);

  // ── Per-model breakdown ──
  console.log("\nPER-MODEL BREAKDOWN:");
  for (const r of results) {
    const sorted = [...r.latencies].sort((a, b) => a - b);
    const elapsed = (r.endedAt - r.startedAt) / 1000;
    const avgLat = sorted.length > 0 ? Math.round(sorted.reduce((a, b) => a + b, 0) / sorted.length) : 0;
    const avgTok = r.successes > 0 ? Math.round((r.promptTokens + r.completionTokens) / r.successes) : 0;
    const reqPerMin = elapsed > 0 ? (r.successes / (elapsed / 60)).toFixed(1) : "0";
    console.log(`  ${r.model}`);
    console.log(`    Success: ${r.successes}/${r.requests} (${r.requests > 0 ? ((r.successes / r.requests) * 100).toFixed(0) : 0}%)  |  Avg latency: ${avgLat}ms  |  Avg tok/req: ${avgTok}  |  Throughput: ${reqPerMin} req/min`);
    console.log(`    Latency: min=${sorted[0] || 0}ms  p50=${percentile(sorted, 50)}ms  p95=${percentile(sorted, 95)}ms  max=${sorted[sorted.length - 1] || 0}ms`);
    console.log(`    Tokens: ${r.promptTokens}p + ${r.completionTokens}c = ${r.promptTokens + r.completionTokens} total`);
    console.log(`    Wall clock: ${elapsed.toFixed(1)}s  |  Provider: ${r.provider}`);
  }

  // ── Leading model ──
  const ranked = [...results]
    .filter((r) => r.requests > 0)
    .sort((a, b) => {
      const rateA = a.successes / a.requests;
      const rateB = b.successes / b.requests;
      if (rateA !== rateB) return rateB - rateA;
      return b.successes - a.successes;
    });
  if (ranked.length > 0) {
    const lead = ranked[0];
    const leadRate = ((lead.successes / lead.requests) * 100).toFixed(0);
    const leadAvgTok = lead.successes > 0 ? Math.round((lead.promptTokens + lead.completionTokens) / lead.successes) : 0;
    console.log(`\n  LEADING MODEL: ${lead.model} — ${leadRate}% success, ${lead.successes} completions, ${leadAvgTok} avg tok/req`);
  }

  // ── Timing rollup ──
  console.log(`\n  TIMING ROLLUP:`);
  console.log(`    Wall clock: ${totalDuration.toFixed(1)}s`);
  console.log(`    Configured: ${DURATION_SECS}s per model`);
  console.log(`    Timeout:    ${REQUEST_TIMEOUT_MS}ms per request`);
  const timeInFlight = results.reduce((s, r) => s + r.latencies.reduce((a, b) => a + b, 0), 0);
  const timeInTimeout = results.reduce((s, r) => s + r.failures * REQUEST_TIMEOUT_MS, 0);
  console.log(`    Time in successful requests: ${(timeInFlight / 1000).toFixed(1)}s`);
  console.log(`    Time lost to timeouts:       ${(timeInTimeout / 1000).toFixed(1)}s (${totalFail} failures × ${REQUEST_TIMEOUT_MS / 1000}s)`);

  const errors = results.flatMap((r) => r.errors);
  if (errors.length > 0) {
    console.log("\nErrors:");
    for (const e of [...new Set(errors)]) console.log(`  - ${e}`);
  }
  console.log("=".repeat(80));
}

function getArg(flag: string): string | undefined {
  const idx = process.argv.indexOf(flag);
  return idx >= 0 && idx + 1 < process.argv.length ? process.argv[idx + 1] : undefined;
}

async function main() {
  console.log(`Pistachio Throughput Test`);
  console.log(`  Target:   ${BASE_URL}`);
  console.log(`  Duration: ${DURATION_SECS}s per model`);
  console.log(`  Timeout:  ${REQUEST_TIMEOUT_MS}ms per request`);
  console.log(`  Delay:    ${DELAY_MS}ms between requests`);
  console.log(`  Tier:     ${PROMPT_SET} (max_tokens=${TIER_MAX_TOKENS})`);
  console.log("");

  // 1. Get available models
  console.log("Fetching models...");
  const models = await getModels();
  if (models.length === 0) {
    console.error("No models with available lanes");
    process.exit(1);
  }
  console.log(`  Found: ${models.join(", ")}`);

  // 2. Claim one lane per model
  console.log("\nClaiming lanes...");
  const claims: Array<{ model: string; claim: Awaited<ReturnType<typeof claim>> }> = [];
  for (const model of models) {
    try {
      const c = await claim(model);
      claims.push({ model, claim: c });
      console.log(`  ${model}: claimed ${c.claim_id} on ${c.session_id.slice(0, 12)}...`);
    } catch (e) {
      console.log(`  ${model}: SKIP — ${(e as Error).message.slice(0, 80)}`);
    }
  }

  if (claims.length === 0) {
    console.error("No lanes claimed — nothing to test");
    process.exit(1);
  }

  // 3. Hammer all models in parallel (each model runs sequential requests on its own lane)
  console.log(`\nRunning ${DURATION_SECS}s sustained test on ${claims.length} model(s) in parallel...\n`);
  const results: ModelStats[] = await Promise.all(
    claims.map(({ model, claim: c }) => hammerModel(model, c)),
  );

  // 4. Release all claims
  console.log("\nReleasing claims...");
  for (const { claim: c } of claims) {
    try {
      await release(c.claim_id);
      console.log(`  Released ${c.claim_id}`);
    } catch {
      console.log(`  Release failed for ${c.claim_id}`);
    }
  }

  // 5. Report
  formatReport(results);
}

main().catch((e) => {
  console.error("Fatal:", e);
  process.exit(1);
});

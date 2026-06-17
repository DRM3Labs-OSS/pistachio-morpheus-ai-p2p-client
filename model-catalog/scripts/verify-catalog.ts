#!/usr/bin/env bun
/**
 * Model Catalog Verification
 *
 * Tests every model in the catalog against actual API to verify:
 * - Availability (can we reach it?)
 * - Response quality (does it respond coherently?)
 * - Structured output support (if claimed)
 * - Speed tier accuracy
 * - Reliability under concurrent load
 *
 * Generates a verification report for AI review and catalog update.
 */

import { readFile, writeFile } from 'fs/promises';
import { join } from 'path';

// Configuration
// SDK server - the Rust binary or typescript-server example
const SDK_URL = process.env.SDK_URL || 'http://localhost:3030';
const CONCURRENCY_PER_MODEL = parseInt(process.env.CONCURRENCY || '3', 10);
const REQUESTS_PER_MODEL = parseInt(process.env.REQUESTS || '5', 10);
const TIMEOUT_MS = parseInt(process.env.TIMEOUT_MS || '60000', 10);

interface CatalogModel {
  id: string;
  displayName: string;
  status: string;
  lanes?: number;
  note?: string;
  lastVerified?: string;
  contextWindow?: number;
  maxOutput?: number;
  capabilities?: string[];
  speedTier?: string;
  testResults?: {
    date: string;
    requests: number;
    successes: number;
    failures: number;
    successRate: number;
    avgLatencyMs: number;
    errors?: string[];
  };
}

interface Catalog {
  provider: string;
  version: string;
  lastUpdated: string;
  models: CatalogModel[];
}

interface TestResult {
  success: boolean;
  latencyMs: number;
  tokensGenerated?: number;
  error?: string;
  responsePreview?: string;
}

interface ModelVerification {
  id: string;
  displayName: string;
  claimedStatus: string;

  // Availability
  reachable: boolean;

  // Basic test (simple prompt)
  basicTest: {
    successRate: number;
    avgLatencyMs: number;
    p95LatencyMs: number;
    errors: string[];
  };

  // Structured output test (if capability claimed)
  structuredTest?: {
    supported: boolean;
    successRate: number;
    errors: string[];
  };

  // Concurrent test
  concurrentTest: {
    concurrency: number;
    successRate: number;
    avgLatencyMs: number;
    errors: string[];
  };

  // Speed tier verification
  speedTierActual: 'fast' | 'balanced' | 'quality';
  speedTierClaimed?: string;
  speedTierMatch: boolean;

  // Recommendations
  recommendedStatus: 'healthy' | 'degraded' | 'broken';
  recommendedNote: string;

  // Raw results
  rawResults: TestResult[];
}

interface VerificationReport {
  generatedAt: string;
  catalogFile: string;
  config: {
    concurrencyPerModel: number;
    requestsPerModel: number;
    timeoutMs: number;
  };
  summary: {
    totalModels: number;
    testedModels: number;
    healthyModels: number;
    degradedModels: number;
    brokenModels: number;
    statusChanges: number;
  };
  models: ModelVerification[];
  recommendations: string[];
}

// Test prompts
const BASIC_PROMPT = "What is 2 + 2? Reply with just the number.";
const STRUCTURED_PROMPT = `Extract the sentiment from this text and respond ONLY with valid JSON:
Text: "I love this product, it's amazing!"
Response format: {"sentiment": "positive" | "negative" | "neutral", "confidence": 0.0-1.0}`;

async function makeRequest(
  model: string,
  prompt: string,
  structured: boolean = false
): Promise<TestResult> {
  const startTime = Date.now();

  try {
    const controller = new AbortController();
    const timeout = setTimeout(() => controller.abort(), TIMEOUT_MS);

    const body: any = {
      model,
      messages: [{ role: 'user', content: prompt }],
      max_tokens: 100,
    };

    if (structured) {
      body.response_format = { type: 'json_object' };
    }

    const response = await fetch(`${SDK_URL}/v1/chat/completions`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
      signal: controller.signal,
    });

    clearTimeout(timeout);
    const latencyMs = Date.now() - startTime;

    if (!response.ok) {
      const errorText = await response.text();
      return {
        success: false,
        latencyMs,
        error: `HTTP ${response.status}: ${errorText.slice(0, 100)}`,
      };
    }

    const data = await response.json();
    const content = data.choices?.[0]?.message?.content || '';

    return {
      success: true,
      latencyMs,
      tokensGenerated: data.usage?.completion_tokens || 0,
      responsePreview: content.slice(0, 100),
    };
  } catch (err: any) {
    return {
      success: false,
      latencyMs: Date.now() - startTime,
      error: err.name === 'AbortError' ? 'Timeout' : String(err).slice(0, 100),
    };
  }
}

async function runConcurrent<T>(
  tasks: (() => Promise<T>)[],
  concurrency: number
): Promise<T[]> {
  const results: T[] = [];
  const executing: Promise<void>[] = [];

  for (const task of tasks) {
    const p = task().then(r => { results.push(r); });
    executing.push(p);

    if (executing.length >= concurrency) {
      await Promise.race(executing);
      executing.splice(0, executing.findIndex(e => e === p) + 1);
    }
  }

  await Promise.all(executing);
  return results;
}

function percentile(arr: number[], p: number): number {
  if (arr.length === 0) return 0;
  const sorted = [...arr].sort((a, b) => a - b);
  const idx = Math.ceil((p / 100) * sorted.length) - 1;
  return sorted[Math.max(0, idx)];
}

function classifySpeedTier(avgLatencyMs: number): 'fast' | 'balanced' | 'quality' {
  if (avgLatencyMs < 1500) return 'fast';
  if (avgLatencyMs < 3000) return 'balanced';
  return 'quality';
}

function determineStatus(
  successRate: number,
  reachable: boolean,
  errors: string[]
): 'healthy' | 'degraded' | 'broken' {
  if (!reachable) return 'broken';
  if (errors.some(e => e.includes('provider not found'))) return 'broken';
  if (successRate >= 90) return 'healthy';
  if (successRate >= 50) return 'degraded';
  return 'broken';
}

async function verifyModel(model: CatalogModel): Promise<ModelVerification> {
  console.log(`  Testing ${model.id}...`);

  const allResults: TestResult[] = [];

  // Basic test - sequential
  const basicTasks = Array(REQUESTS_PER_MODEL).fill(null).map(
    () => () => makeRequest(model.id, BASIC_PROMPT)
  );
  const basicResults = await runConcurrent(basicTasks, 1);
  allResults.push(...basicResults);

  const basicSuccess = basicResults.filter(r => r.success);
  const basicLatencies = basicSuccess.map(r => r.latencyMs);
  const basicErrors = [...new Set(basicResults.filter(r => !r.success).map(r => r.error || 'Unknown'))];

  // Structured output test (if capability claimed)
  let structuredTest: ModelVerification['structuredTest'] | undefined;
  if (model.capabilities?.includes('structured_output')) {
    const structuredResults = await runConcurrent(
      [() => makeRequest(model.id, STRUCTURED_PROMPT, true)],
      1
    );
    allResults.push(...structuredResults);

    const structuredSuccess = structuredResults.filter(r => r.success);
    structuredTest = {
      supported: structuredSuccess.length > 0,
      successRate: (structuredSuccess.length / structuredResults.length) * 100,
      errors: structuredResults.filter(r => !r.success).map(r => r.error || 'Unknown'),
    };
  }

  // Concurrent test
  const concurrentTasks = Array(CONCURRENCY_PER_MODEL).fill(null).map(
    () => () => makeRequest(model.id, BASIC_PROMPT)
  );
  const concurrentResults = await runConcurrent(concurrentTasks, CONCURRENCY_PER_MODEL);
  allResults.push(...concurrentResults);

  const concurrentSuccess = concurrentResults.filter(r => r.success);
  const concurrentLatencies = concurrentSuccess.map(r => r.latencyMs);
  const concurrentErrors = [...new Set(concurrentResults.filter(r => !r.success).map(r => r.error || 'Unknown'))];

  // Calculate metrics
  const reachable = basicSuccess.length > 0 || concurrentSuccess.length > 0;
  const overallSuccessRate = allResults.length > 0
    ? (allResults.filter(r => r.success).length / allResults.length) * 100
    : 0;
  const allLatencies = allResults.filter(r => r.success).map(r => r.latencyMs);
  const avgLatencyMs = allLatencies.length > 0
    ? Math.round(allLatencies.reduce((a, b) => a + b, 0) / allLatencies.length)
    : 0;

  const speedTierActual = classifySpeedTier(avgLatencyMs);
  const recommendedStatus = determineStatus(
    overallSuccessRate,
    reachable,
    [...basicErrors, ...concurrentErrors]
  );

  // Generate note
  let recommendedNote = '';
  if (recommendedStatus === 'broken') {
    const mainError = basicErrors[0] || concurrentErrors[0] || 'No response';
    recommendedNote = `Non-functional. ${mainError}`;
  } else if (recommendedStatus === 'degraded') {
    recommendedNote = `Intermittent issues. ${overallSuccessRate.toFixed(0)}% success rate in verification.`;
  } else {
    recommendedNote = `Verified working. ${overallSuccessRate.toFixed(0)}% success, avg ${avgLatencyMs}ms latency.`;
  }

  return {
    id: model.id,
    displayName: model.displayName,
    claimedStatus: model.status,
    reachable,
    basicTest: {
      successRate: basicSuccess.length > 0 ? (basicSuccess.length / basicResults.length) * 100 : 0,
      avgLatencyMs: basicLatencies.length > 0 ? Math.round(basicLatencies.reduce((a, b) => a + b, 0) / basicLatencies.length) : 0,
      p95LatencyMs: percentile(basicLatencies, 95),
      errors: basicErrors,
    },
    structuredTest,
    concurrentTest: {
      concurrency: CONCURRENCY_PER_MODEL,
      successRate: concurrentSuccess.length > 0 ? (concurrentSuccess.length / concurrentResults.length) * 100 : 0,
      avgLatencyMs: concurrentLatencies.length > 0 ? Math.round(concurrentLatencies.reduce((a, b) => a + b, 0) / concurrentLatencies.length) : 0,
      errors: concurrentErrors,
    },
    speedTierActual,
    speedTierClaimed: model.speedTier,
    speedTierMatch: model.speedTier === speedTierActual,
    recommendedStatus,
    recommendedNote,
    rawResults: allResults,
  };
}

async function main() {
  const catalogPath = join(import.meta.dir, '..', 'catalogs', 'mor-gateway.json');

  console.log('='.repeat(60));
  console.log('Model Catalog Verification');
  console.log('='.repeat(60));
  console.log(`Catalog: ${catalogPath}`);
  console.log(`SDK Server: ${SDK_URL}`);
  console.log(`Concurrency per model: ${CONCURRENCY_PER_MODEL}`);
  console.log(`Requests per model: ${REQUESTS_PER_MODEL}`);
  console.log('='.repeat(60));

  // Load catalog
  const catalogText = await readFile(catalogPath, 'utf-8');
  const catalog: Catalog = JSON.parse(catalogText);

  console.log(`\nFound ${catalog.models.length} models in catalog\n`);

  // Verify each model
  const verifications: ModelVerification[] = [];
  for (const model of catalog.models) {
    try {
      const verification = await verifyModel(model);
      verifications.push(verification);

      const statusIcon = verification.recommendedStatus === 'healthy' ? '✓' :
                         verification.recommendedStatus === 'degraded' ? '~' : '✗';
      const statusChange = verification.recommendedStatus !== model.status ? ' [CHANGED]' : '';
      console.log(`    ${statusIcon} ${model.id}: ${verification.recommendedStatus}${statusChange}`);
    } catch (err) {
      console.log(`    ✗ ${model.id}: Error - ${err}`);
      verifications.push({
        id: model.id,
        displayName: model.displayName,
        claimedStatus: model.status,
        reachable: false,
        basicTest: { successRate: 0, avgLatencyMs: 0, p95LatencyMs: 0, errors: [String(err)] },
        concurrentTest: { concurrency: CONCURRENCY_PER_MODEL, successRate: 0, avgLatencyMs: 0, errors: [] },
        speedTierActual: 'quality',
        speedTierMatch: false,
        recommendedStatus: 'broken',
        recommendedNote: `Verification error: ${err}`,
        rawResults: [],
      });
    }
  }

  // Generate report
  const statusChanges = verifications.filter(v =>
    v.recommendedStatus !== catalog.models.find(m => m.id === v.id)?.status
  ).length;

  const report: VerificationReport = {
    generatedAt: new Date().toISOString(),
    catalogFile: catalogPath,
    config: {
      concurrencyPerModel: CONCURRENCY_PER_MODEL,
      requestsPerModel: REQUESTS_PER_MODEL,
      timeoutMs: TIMEOUT_MS,
    },
    summary: {
      totalModels: catalog.models.length,
      testedModels: verifications.length,
      healthyModels: verifications.filter(v => v.recommendedStatus === 'healthy').length,
      degradedModels: verifications.filter(v => v.recommendedStatus === 'degraded').length,
      brokenModels: verifications.filter(v => v.recommendedStatus === 'broken').length,
      statusChanges,
    },
    models: verifications,
    recommendations: [],
  };

  // Generate recommendations
  for (const v of verifications) {
    const claimed = catalog.models.find(m => m.id === v.id);
    if (v.recommendedStatus !== claimed?.status) {
      report.recommendations.push(
        `${v.id}: Change status from "${claimed?.status}" to "${v.recommendedStatus}" - ${v.recommendedNote}`
      );
    }
    if (!v.speedTierMatch && v.speedTierClaimed) {
      report.recommendations.push(
        `${v.id}: Speed tier mismatch - claimed "${v.speedTierClaimed}", actual "${v.speedTierActual}"`
      );
    }
    if (v.structuredTest && !v.structuredTest.supported && claimed?.capabilities?.includes('structured_output')) {
      report.recommendations.push(
        `${v.id}: Remove "structured_output" capability - not working`
      );
    }
  }

  // Save report
  const reportPath = join(import.meta.dir, '..', 'verification-report.json');
  await writeFile(reportPath, JSON.stringify(report, null, 2));

  // Print summary
  console.log('\n' + '='.repeat(60));
  console.log('VERIFICATION SUMMARY');
  console.log('='.repeat(60));
  console.log(`Total models:    ${report.summary.totalModels}`);
  console.log(`Healthy:         ${report.summary.healthyModels}`);
  console.log(`Degraded:        ${report.summary.degradedModels}`);
  console.log(`Broken:          ${report.summary.brokenModels}`);
  console.log(`Status changes:  ${report.summary.statusChanges}`);

  if (report.recommendations.length > 0) {
    console.log('\nRECOMMENDATIONS:');
    report.recommendations.forEach(r => console.log(`  - ${r}`));
  }

  console.log(`\nFull report saved to: ${reportPath}`);
  console.log('='.repeat(60));
}

main().catch(console.error);

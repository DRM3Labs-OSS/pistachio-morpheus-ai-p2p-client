#!/usr/bin/env bun
/**
 * Apply Verification Report to Catalog
 *
 * Reads the verification report and updates the catalog with:
 * - New status values
 * - Updated notes
 * - Test results
 * - lastVerified timestamps
 *
 * Run after reviewing the verification report.
 */

import { readFile, writeFile } from 'fs/promises';
import { join } from 'path';

interface VerificationReport {
  generatedAt: string;
  models: Array<{
    id: string;
    recommendedStatus: string;
    recommendedNote: string;
    basicTest: {
      successRate: number;
      avgLatencyMs: number;
    };
    concurrentTest: {
      successRate: number;
      avgLatencyMs: number;
    };
    rawResults: Array<{
      success: boolean;
      latencyMs: number;
    }>;
  }>;
}

interface CatalogModel {
  id: string;
  displayName: string;
  status: string;
  note?: string;
  lastVerified?: string;
  testResults?: {
    date: string;
    requests: number;
    successes: number;
    failures: number;
    successRate: number;
    avgLatencyMs: number;
    errors?: string[];
  };
  [key: string]: any;
}

interface Catalog {
  provider: string;
  version: string;
  lastUpdated: string;
  models: CatalogModel[];
}

async function main() {
  const reportPath = join(import.meta.dir, '..', 'verification-report.json');
  const catalogPath = join(import.meta.dir, '..', 'catalogs', 'mor-gateway.json');

  console.log('Applying verification report to catalog...\n');

  // Load report
  let report: VerificationReport;
  try {
    const reportText = await readFile(reportPath, 'utf-8');
    report = JSON.parse(reportText);
  } catch (err) {
    console.error('Error loading report. Run verify-catalog.ts first.');
    process.exit(1);
  }

  // Load catalog
  const catalogText = await readFile(catalogPath, 'utf-8');
  const catalog: Catalog = JSON.parse(catalogText);

  // Track changes
  const changes: string[] = [];

  // Apply updates
  for (const verification of report.models) {
    const model = catalog.models.find(m => m.id === verification.id);
    if (!model) continue;

    const oldStatus = model.status;
    const newStatus = verification.recommendedStatus;

    // Update status
    if (oldStatus !== newStatus) {
      model.status = newStatus;
      changes.push(`${model.id}: ${oldStatus} → ${newStatus}`);
    }

    // Update note
    model.note = verification.recommendedNote;

    // Update lastVerified
    model.lastVerified = report.generatedAt;

    // Update test results
    const totalRequests = verification.rawResults.length;
    const successes = verification.rawResults.filter(r => r.success).length;
    const latencies = verification.rawResults.filter(r => r.success).map(r => r.latencyMs);
    const avgLatencyMs = latencies.length > 0
      ? Math.round(latencies.reduce((a, b) => a + b, 0) / latencies.length)
      : 0;

    model.testResults = {
      date: report.generatedAt,
      requests: totalRequests,
      successes,
      failures: totalRequests - successes,
      successRate: totalRequests > 0 ? Math.round((successes / totalRequests) * 100) : 0,
      avgLatencyMs,
    };
  }

  // Update catalog metadata
  catalog.lastUpdated = new Date().toISOString();

  // Bump version
  const [major, minor, patch] = catalog.version.split('.').map(Number);
  catalog.version = `${major}.${minor}.${patch + 1}`;

  // Save catalog
  await writeFile(catalogPath, JSON.stringify(catalog, null, 2));

  console.log('Changes applied:');
  if (changes.length > 0) {
    changes.forEach(c => console.log(`  - ${c}`));
  } else {
    console.log('  (no status changes)');
  }

  console.log(`\nCatalog updated: ${catalogPath}`);
  console.log(`New version: ${catalog.version}`);
}

main().catch(console.error);

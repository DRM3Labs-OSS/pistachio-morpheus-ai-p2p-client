// ============================================================================
// Pistachio - Model Types
// ============================================================================
//
// CATALOG IS SOURCE OF TRUTH
// All model data flows from the catalog. SDK data enriches with live stats.
// ============================================================================

import type { ProviderAvailability } from "./session";
import type { CircuitState } from "./circuit";

export type Capability =
  | "structured_output"
  | "reasoning"
  | "vision"
  | "code"
  | "multilingual"
  | "function_calling"
  | "streaming"
  | "web_search"
  | "long_context"
  | "agents"
  | "audio";

export type ModelMode = "chat";
export type PlaygroundMode = "chat";

export type ContextTier = "small" | "medium" | "large" | "huge";
// small: <8K, medium: 8-32K, large: 32-64K, huge: 64K+
export type SpeedTier = "fast" | "balanced" | "quality";
export type CostTier = "allotment";
export type ModelStatus = "healthy" | "degraded" | "broken" | "unknown";

/**
 * Reliability tier - derived from status + testResults
 * Static catalog assessment of model reliability
 */
export type ReliabilityTier =
  | "untested"
  | "solid"
  | "moderate"
  | "poor"
  | "broken";

/**
 * Derive reliability tier from model status and test results
 * Cascading logic: status requires test data to be meaningful
 */
export function getReliabilityTier(
  status: ModelStatus,
  testResults?: { successRate: number },
): ReliabilityTier {
  // Broken is broken, regardless of test data
  if (status === "broken") return "broken";

  // No test data = untested
  if (!testResults) return "untested";

  const rate = testResults.successRate;

  // Degraded status or low success = poor
  if (status === "degraded" || rate < 50) return "poor";

  // Healthy with good success rate
  if (rate >= 90) return "solid";
  if (rate >= 50) return "moderate";

  return "poor";
}

// MOR only
export type NetworkId = "morpheus";
export type ProviderType = "mor_gateway";

// ============================================================================
// Catalog Types (Source of Truth)
// ============================================================================

/** Test results from probing a model */
export interface TestResults {
  date: string;
  requests: number;
  successes: number;
  failures: number;
  successRate: number;
  avgLatencyMs: number;
  errors?: string[];
  /** Verified context window from probing (tokens). undefined = not tested */
  testedContext?: number;
  /** Context test details: which sizes passed/failed */
  contextTests?: {
    size: number;
    passed: boolean;
    error?: string;
  }[];
}

/** Model definition from catalog (source of truth) */
export interface CatalogModel {
  id: string;
  displayName: string;
  status: ModelStatus;
  lanes: number;
  note: string;
  lastVerified: string;
  contextWindow: number;
  maxOutput: number;
  capabilities: Capability[];
  modes: ModelMode[];
  contextTier: ContextTier;
  speedTier: SpeedTier;
  hidden?: boolean;
  testResults?: TestResults;
}

/** Full catalog from JSON */
export interface Catalog {
  provider: string;
  version: string;
  lastUpdated: string;
  models: CatalogModel[];
}

// ============================================================================
// Model Spec (Unified view - catalog + live SDK data)
// ============================================================================

/** Model spec combining catalog truth with live SDK data */
export interface ModelSpec {
  // Identity
  id: string;
  displayName: string;
  provider?: ProviderType;
  family?: string;
  params_b?: number;

  // From catalog (truth)
  contextWindow: number;
  context_length?: number; // Alias for contextWindow from API
  maxOutput?: number;
  capabilities?: Capability[];
  modes?: ModelMode[];
  contextTier?: ContextTier;
  speedTier: SpeedTier;
  costTier: CostTier;
  status: ModelStatus;
  lanes?: number;
  sessions?: number;
  lanes_active?: number;
  lanes_available?: number;
  note?: string;
  lastVerified?: string;
  hidden?: boolean;
  testResults?: TestResults;
  avgLatencyMs?: number;

  // From SDK (live)
  providerCount?: number;

  // Provider awareness
  /** Provider endpoint URL */
  providerEndpoint?: string;
  /** Whether provider is blocked (known non-responsive) */
  providerBlocked?: boolean;
  /** Provider availability status */
  providerAvailability?: ProviderAvailability;
  /** Number of lanes with working providers */
  availableLanes?: number;
  /** Whether this model is excluded via Settings > Blacklist */
  excluded?: boolean;

  // Deprecated - remove after cleanup
  stakeId?: string;
}

// ============================================================================
// Provider Types
// ============================================================================

export interface ProviderHealth {
  available: number;
  total: number;
  healthPct: number;
}

export interface ProviderStatus {
  provider: ProviderType;
  health: ProviderHealth;
  circuitState: CircuitState;
  models: ModelSpec[];
}

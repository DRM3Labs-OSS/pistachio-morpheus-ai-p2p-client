// ============================================================================
// Test Types
// ============================================================================

export interface LoadTestConfig {
  concurrency: number;
  requestCount: number;
  modelId?: string;
  prompt: string;
  maxTokens: number;
}

export interface LoadTestResult {
  id: string;
  startedAt: number;
  completedAt: number;
  config: LoadTestConfig;
  results: {
    total: number;
    succeeded: number;
    failed: number;
    avgLatencyMs: number;
    minLatencyMs: number;
    maxLatencyMs: number;
    p50LatencyMs: number;
    p95LatencyMs: number;
    p99LatencyMs: number;
    requestsPerSecond: number;
    tokensPerSecond: number;
  };
  errors: Array<{
    message: string;
    count: number;
  }>;
}

// ============================================================================
// Circuit Breaker Types
// ============================================================================

export type CircuitState = "closed" | "open" | "half_open";

export interface CircuitBreakerState {
  state: CircuitState;
  failures: number;
  successes: number;
  lastFailure: number | null;
  lastSuccess: number | null;
  openedAt: number | null;
}

export interface CircuitStats {
  total: number;
  closed: number;
  open: number;
  halfOpen: number;
}

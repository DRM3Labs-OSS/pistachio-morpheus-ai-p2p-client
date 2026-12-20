import type { PlanModelTarget } from "../../types";

export interface EditingTemplate {
  id: string;
  name: string;
  targets: PlanModelTarget[];
  isStock: boolean;
}

export interface LiveActual {
  modelId: string;
  actual: number;
  committed: number;
  provider: string | null;
  providerShort: string | null;
  avgDurationSecs?: number | null;
}

export interface TemplateEntry {
  id: string;
  name: string;
  desc: string;
  isStock: boolean;
  group?: string;
  targets?: Array<{ modelId: string; displayName: string }>;
}

export interface ModelHealthStatus {
  provider: string;
  model: string;
  last_status: string;
  last_tested_at: string;
  success_rate: number;
}

export interface BackendStatus {
  state: string;
  plan: {
    id: string;
    name: string;
    targets: Array<{
      modelId: string;
      displayName: string;
      targetSessions: number;
      morPerSession: number;
      priority: number;
      provider?: string;
      providerEndpoint?: string;
    }>;
  } | null;
  modelStatuses: Array<{
    modelId: string;
    displayName: string;
    priority: number;
    targetSessions: number;
    actualSessions: number;
    delta: number;
    morCommitted: number;
    morPerSession: number;
    morNeeded: number;
    earliestExpiry: number | null;
    nextAction: string | null;
    failureCount: number;
    paused: boolean;
  }>;
  log: Array<{
    timestamp: number;
    action: string;
    modelId: string;
    displayName: string;
    message: string;
    morAmount: number | null;
    success: boolean;
    error?: string;
    txHash?: string;
  }>;
  lastTickAt: number;
  nextTickAt: number;
  tickIntervalMs: number;
  isPlanPrimary?: boolean;
  machineId?: string;
}

export function formatCountdown(ms: number): string {
  if (ms <= 0) return "now";
  const secs = Math.floor(ms / 1000);
  if (secs < 60) return `${secs}s`;
  if (secs < 3600) return `${Math.floor(secs / 60)}m ${secs % 60}s`;
  return `${Math.floor(secs / 3600)}h ${Math.floor((secs % 3600) / 60)}m`;
}

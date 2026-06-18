export interface ProtocolEvent {
  timestamp: string;
  level: string;
  category: string;
  message: string;
  data?: {
    method?: string;
    session?: string;
    provider?: string;
    endpoint?: string;
    latency_ms?: number;
    error?: string;
    model?: string;
    stake_mor?: string;
    lanes_active?: number;
    lanes_total?: number;
    attempt?: number;
    pubkey_len?: number;
  };
  trace_id?: string;
}

export interface SessionDetail {
  sessionId: string;
  stakeMor: string;
  openedAt: number;
  expiresAt: number;
  tcpCalls?: number;
  tcpErrors?: number;
}

export interface SessionGroup {
  model: string;
  modelId: string;
  sessions: number;
  totalStakeMor: string;
  provider: string;
  providerEndpoint: string;
  status: string;
  sessionDetails: SessionDetail[];
}

export interface TracerStats {
  totalSessions: number;
  totalStake: number;
  initCount: number;
  promptCount: number;
  errorCount: number;
  successCount: number;
  avgInitMs: number;
  successRate: number;
}

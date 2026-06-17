export function estimateTokens(text: string): number {
  return Math.ceil(text.length / 4);
}

export const PAYLOAD_BUDGET_BYTES = 3200;

export function estimatePayloadBytes(
  messages: Array<{ role: string; content: string }>,
): number {
  return messages.reduce(
    (sum, m) => sum + m.content.length + m.role.length + 30,
    2,
  );
}

export function compactToPayloadBudget<
  T extends { role: string; content: string },
>(
  messages: T[],
  budgetBytes: number = PAYLOAD_BUDGET_BYTES,
): { kept: T[]; droppedCount: number } {
  const system = messages.filter((m) => m.role === "system");
  const nonSystem = messages.filter((m) => m.role !== "system");
  const systemBytes = estimatePayloadBytes(system);
  const remaining = budgetBytes - systemBytes;
  let used = 0;
  const kept: T[] = [];
  for (let i = nonSystem.length - 1; i >= 0; i--) {
    const b = nonSystem[i].content.length + nonSystem[i].role.length + 30;
    if (used + b > remaining) break;
    kept.unshift(nonSystem[i]);
    used += b;
  }
  return {
    kept: [...system, ...kept],
    droppedCount: nonSystem.length - kept.length,
  };
}

export interface CompactInput {
  messages: Array<{ role: "user" | "assistant"; content: string }>;
  systemPromptTokens: number;
  pendingInput: string;
  maxTokens: number;
  contextWindow: number;
}

export interface CompactResult<T> {
  kept: T[];
  droppedCount: number;
  usedTokens: number;
  budget: number;
}

export function compactByTokens<T extends { content: string }>(
  messages: T[],
  opts: {
    systemPromptTokens: number;
    pendingInput: string;
    maxTokens: number;
    contextWindow: number;
  },
): CompactResult<T> {
  const safetyMargin = 512;
  const budget = Math.max(
    0,
    opts.contextWindow -
      opts.maxTokens -
      opts.systemPromptTokens -
      estimateTokens(opts.pendingInput) -
      safetyMargin,
  );
  let used = 0;
  const kept: T[] = [];
  for (let i = messages.length - 1; i >= 0; i--) {
    const t = estimateTokens(messages[i].content);
    if (used + t > budget) break;
    kept.unshift(messages[i]);
    used += t;
  }
  return {
    kept,
    droppedCount: messages.length - kept.length,
    usedTokens: used,
    budget,
  };
}

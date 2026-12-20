import { buildPreamble } from "./preamble";
import {
  compactByTokens,
  estimateTokens,
  compactToPayloadBudget,
  PAYLOAD_BUDGET_BYTES,
} from "./compact";
import type { Message } from "./chatTypes";
import type { ChatSettings } from "./ChatSettingsPanel";

export type ApiMessage = {
  role: "system" | "user" | "assistant";
  content: string;
};

interface BuildApiMessagesArgs {
  settings: ChatSettings;
  messages: Message[];
  pendingContent: string;
  contextWindow: number;
  /** Pre-computed summary note, if the summarize strategy already ran. */
  summaryNote?: string | null;
  /** When true, applies the "recent" token-compaction strategy. */
  applyRecentStrategy: boolean;
}

/** Build the OpenAI-style messages array (system + context + pending user
 *  turn), applying the configured context strategy and payload budget. */
export function buildApiMessages({
  settings,
  messages,
  pendingContent,
  contextWindow,
  summaryNote = null,
  applyRecentStrategy,
}: BuildApiMessagesArgs): ApiMessage[] {
  const preambleText = buildPreamble(settings);

  let contextMessages = messages;
  if (applyRecentStrategy && settings.contextStrategy === "recent") {
    const systemTextForBudget = [preambleText, settings.systemPrompt]
      .filter(Boolean)
      .join("\n\n");
    const systemTokensForBudget = systemTextForBudget
      ? estimateTokens(systemTextForBudget)
      : 0;
    const result = compactByTokens(messages, {
      systemPromptTokens: systemTokensForBudget,
      pendingInput: pendingContent,
      maxTokens: settings.maxTokens,
      contextWindow,
    });
    contextMessages = result.kept as typeof messages;
  } else if (applyRecentStrategy && settings.contextStrategy === "summarize") {
    // Summarization already ran upstream; `messages` is the recent slice.
    contextMessages = messages;
  }

  const payloadGuard = compactToPayloadBudget(
    contextMessages.map((m) => ({ role: m.role, content: m.content })),
    PAYLOAD_BUDGET_BYTES,
  );
  if (payloadGuard.droppedCount > 0) {
    contextMessages = contextMessages.slice(-payloadGuard.kept.length);
  }

  const systemContent = [
    preambleText,
    summaryNote ? `Prior conversation summary:\n${summaryNote}` : "",
    settings.systemPrompt,
  ]
    .filter(Boolean)
    .join("\n\n");

  const apiMessages: ApiMessage[] = [];
  if (systemContent)
    apiMessages.push({ role: "system", content: systemContent });
  apiMessages.push(
    ...contextMessages.map((m) => ({ role: m.role, content: m.content })),
    { role: "user" as const, content: pendingContent },
  );
  return apiMessages;
}

export interface ContextPreview {
  messageCount: number;
  estimatedTokens: number;
  truncated: boolean;
  originalCount: number;
}

/** Compute the live context-window preview shown in the chat header. */
export function getContextPreview(
  settings: ChatSettings,
  messages: Message[],
  input: string,
  contextWindow: number,
): ContextPreview {
  const preambleText = buildPreamble(settings);
  const systemText = [preambleText, settings.systemPrompt]
    .filter(Boolean)
    .join("\n\n");
  const systemTokens = systemText ? estimateTokens(systemText) : 0;

  let contextMessages = messages;
  let truncated = false;
  if (settings.contextStrategy === "recent") {
    const result = compactByTokens(messages, {
      systemPromptTokens: systemTokens,
      pendingInput: input,
      maxTokens: settings.maxTokens,
      contextWindow,
    });
    contextMessages = result.kept as typeof messages;
    truncated = result.droppedCount > 0;
  } else if (settings.contextStrategy === "summarize") {
    truncated = messages.length > 6;
    contextMessages = messages.slice(-6);
  }
  const messagesTokens = contextMessages.reduce(
    (sum, m) => sum + estimateTokens(m.content),
    0,
  );
  const inputTokens = estimateTokens(input);
  return {
    messageCount:
      contextMessages.length + (input ? 1 : 0) + (systemText ? 1 : 0),
    estimatedTokens: systemTokens + messagesTokens + inputTokens,
    truncated,
    originalCount: messages.length,
  };
}

/** Lightweight system-only message builder for error/catch paths. */
export function buildCatchApiMessages(
  settings: ChatSettings,
  messages: Message[],
  pendingContent: string,
  contextWindow: number,
): ApiMessage[] {
  const preambleText = buildPreamble(settings);
  const systemText = [preambleText, settings.systemPrompt]
    .filter(Boolean)
    .join("\n\n");
  let contextMessages = messages;
  if (settings.contextStrategy === "recent") {
    const r = compactByTokens(messages, {
      systemPromptTokens: systemText ? estimateTokens(systemText) : 0,
      pendingInput: pendingContent,
      maxTokens: settings.maxTokens,
      contextWindow,
    });
    contextMessages = r.kept as typeof messages;
  }
  const apiMessages: ApiMessage[] = [];
  if (systemText) apiMessages.push({ role: "system", content: systemText });
  apiMessages.push(
    ...contextMessages.map((m) => ({ role: m.role, content: m.content })),
    { role: "user" as const, content: pendingContent },
  );
  return apiMessages;
}

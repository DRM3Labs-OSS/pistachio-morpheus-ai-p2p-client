import { chatApi } from "../../api/client";
import { extractMediaUrls } from "../../api/client/inference/chat";
import { isNoSessionError, friendlyError } from "./chatErrors";
import type { ApiMessage } from "./chatContext";
import {
  extractSources,
  shouldFailover,
  findUntriedModel,
  triedModelsNote,
} from "./chatSendHelpers";
import type { Message } from "./chatTypes";
import type { ModelSpec, SessionInfo } from "../../types";

type ChatSettings = {
  temperature: number;
  maxTokens: number;
};

export interface SendPathContext {
  assistantId: string;
  apiMessages: ApiMessage[];
  settings: ChatSettings;
  startTime: number;
  models: ModelSpec[];
  sessions: SessionInfo[];
  triedModels: Set<string>;
  selectedModel: string;
  initialModel: string;
  initialModelName: string;
  pendingContent: string;
  abortSignal?: AbortSignal;
  resetTimeout: () => void;
  patchAssistant: (assistantId: string, patch: Partial<Message>) => void;
  setSelectedModel: (id: string) => void;
  setLoading: (v: boolean) => void;
  setPendingRetryContent: (v: string | null) => void;
  handleNoSession: (assistantId: string, pending: string) => void;
}

/** Builds the OpenAI-style request body for the current model. */
function makeBaseReq(ctx: SendPathContext, currentModel: string, stream: boolean) {
  return {
    messages: ctx.apiMessages,
    model: currentModel || undefined,
    temperature: ctx.settings.temperature,
    ...(ctx.settings.maxTokens > 0
      ? { max_tokens: ctx.settings.maxTokens }
      : {}),
    stream,
  };
}

/** Normalize an OpenAI-style usage object into a Message.tokens value. */
function usageToTokens(
  usage:
    | { prompt_tokens: number; completion_tokens: number; total_tokens: number }
    | null
    | undefined,
): Message["tokens"] {
  return usage
    ? {
        prompt: usage.prompt_tokens,
        completion: usage.completion_tokens,
        total: usage.total_tokens,
      }
    : undefined;
}

/** Normalize a _pistachio meta object into a Message.meta value. */
function pistachioToMeta(
  p:
    | { session_id?: string; provider?: string; stake_mor?: string }
    | null
    | undefined,
): Message["meta"] {
  return p
    ? { sessionId: p.session_id, provider: p.provider, stake: p.stake_mor }
    : undefined;
}

/** Mutable cursor for the model currently being tried during a send. */
interface ModelCursor {
  id: string;
  name: string;
}

/** Returns a failover fn that advances the cursor to the next untried staked
 *  model, announcing the switch on the assistant message. */
function makeFailover(ctx: SendPathContext, cursor: ModelCursor) {
  return (): boolean => {
    const untried = findUntriedModel(ctx.models, ctx.sessions, ctx.triedModels);
    if (!untried) return false;
    ctx.patchAssistant(ctx.assistantId, {
      content: `⟳ Provider rejected **${cursor.name}**. Trying **${untried.displayName}**…`,
      isStreaming: true,
    });
    cursor.id = untried.id;
    cursor.name = untried.displayName;
    ctx.setSelectedModel(untried.id);
    return true;
  };
}

/** Streaming send path with model failover. */
export async function runStreamingSend(ctx: SendPathContext): Promise<void> {
  const { assistantId, patchAssistant } = ctx;
  const cursor: ModelCursor = {
    id: ctx.initialModel,
    name: ctx.initialModelName,
  };
  const tryFailover = makeFailover(ctx, cursor);

  const maxTries = 6;
  for (let attempt = 0; attempt < maxTries; attempt++) {
    ctx.triedModels.add(cursor.id);
    const { stream: _drop, ...streamReq } = makeBaseReq(ctx, cursor.id, true);
    void _drop;

    let accumulated = "";
    let thinkingAccumulated = "";
    let imagesAccumulated: string[] = [];
    let videosAccumulated: string[] = [];
    let streamError: string | null = null;
    let streamMeta: {
      session_id?: string;
      provider?: string;
      stake_mor?: string;
      trace_id?: string;
      latency_ms?: number;
    } | null = null;
    let streamUsage: {
      prompt_tokens: number;
      completion_tokens: number;
      total_tokens: number;
    } | null = null;

    for await (const event of chatApi.stream(streamReq, ctx.abortSignal)) {
      ctx.resetTimeout();
      if (event.type === "content") {
        accumulated += event.content;
        patchAssistant(assistantId, { content: accumulated, isStreaming: true });
      } else if (event.type === "thinking") {
        thinkingAccumulated += event.content;
        patchAssistant(assistantId, {
          thinking: thinkingAccumulated,
          isStreaming: true,
        });
      } else if (event.type === "media") {
        if (event.images?.length) {
          imagesAccumulated = [...imagesAccumulated, ...event.images];
        }
        if (event.videos?.length) {
          videosAccumulated = [...videosAccumulated, ...event.videos];
        }
        patchAssistant(assistantId, {
          ...(imagesAccumulated.length > 0 ? { images: imagesAccumulated } : {}),
          ...(videosAccumulated.length > 0 ? { videos: videosAccumulated } : {}),
          isStreaming: true,
        });
      } else if (event.type === "meta") {
        streamMeta = event.pistachio;
        streamUsage = event.usage ?? null;
      } else if (event.type === "error") {
        streamError = event.message;
        break;
      } else if (event.type === "done") {
        break;
      }
    }

    if (streamError) {
      if (isNoSessionError(streamError)) {
        ctx.handleNoSession(assistantId, ctx.pendingContent);
        return;
      }
      if (shouldFailover(streamError) && tryFailover()) continue;
      patchAssistant(assistantId, {
        content: accumulated || `**Error:** ${friendlyError(streamError)}`,
        isStreaming: false,
        model: cursor.id,
      });
      ctx.setLoading(false);
      return;
    }

    const sources = extractSources(accumulated);
    const latencyMs = streamMeta?.latency_ms ?? Date.now() - ctx.startTime;
    const streamRawResponse = {
      id: `chatcmpl-${Date.now()}`,
      object: "chat.completion",
      model: cursor.id,
      _streamed: true,
      choices: [
        {
          index: 0,
          message: {
            role: "assistant",
            content: accumulated,
            ...(thinkingAccumulated ? { thinking: thinkingAccumulated } : {}),
          },
          finish_reason: "stop",
        },
      ],
      ...(streamUsage ? { usage: streamUsage } : {}),
      ...(streamMeta ? { _pistachio: streamMeta } : {}),
    };
    const hasMedia =
      imagesAccumulated.length > 0 || videosAccumulated.length > 0;
    patchAssistant(assistantId, {
      content: accumulated || (hasMedia ? "" : "No response"),
      thinking: thinkingAccumulated || undefined,
      images: imagesAccumulated.length > 0 ? imagesAccumulated : undefined,
      videos: videosAccumulated.length > 0 ? videosAccumulated : undefined,
      model: cursor.id,
      latencyMs,
      isStreaming: false,
      sources: sources.length > 0 ? sources : undefined,
      rawRequest: makeBaseReq(ctx, cursor.id, true),
      rawResponse: streamRawResponse,
      tokens: usageToTokens(streamUsage),
      meta: pistachioToMeta(streamMeta),
    });
    ctx.setLoading(false);
    return;
  }

  patchAssistant(assistantId, {
    content: `**Error:** All models failed.${triedModelsNote(ctx.triedModels.size)}`,
    isStreaming: false,
  });
  ctx.setLoading(false);
}

/** Non-streaming send path with model failover. */
export async function runNonStreamingSend(ctx: SendPathContext): Promise<void> {
  const { assistantId, patchAssistant } = ctx;
  const cursor: ModelCursor = {
    id: ctx.initialModel,
    name: ctx.initialModelName,
  };
  const tryFailover = makeFailover(ctx, cursor);

  let result: Awaited<ReturnType<typeof chatApi.send>> | null = null;
  let triedAny = false;
  const maxTries = 6;
  for (let attempt = 0; attempt < maxTries; attempt++) {
    ctx.triedModels.add(cursor.id);
    triedAny = true;
    result = await chatApi.send(makeBaseReq(ctx, cursor.id, false));
    ctx.resetTimeout();
    if (result.ok) break;

    const errMsg =
      typeof result.error === "string"
        ? result.error
        : String(result.error || "");
    if (!shouldFailover(errMsg)) break;
    if (!tryFailover()) break;
  }

  if (!result || !result.ok) {
    const errMsg =
      typeof result?.error === "string"
        ? result!.error
        : String(result?.error || "Unknown error");
    if (isNoSessionError(errMsg)) {
      ctx.handleNoSession(assistantId, ctx.pendingContent);
      return;
    }
    const lowerErr = errMsg.toLowerCase();
    if (
      lowerErr.includes("invalid signature") ||
      lowerErr.includes("payload_too_large")
    ) {
      ctx.setPendingRetryContent(ctx.pendingContent);
      patchAssistant(assistantId, {
        content: `**Payload too large.** Conversation exceeded the provider signing limit. Compact to trim older messages, or clear the thread.`,
        isStreaming: false,
      });
      ctx.setLoading(false);
      return;
    }
    const triedNote = triedAny ? triedModelsNote(ctx.triedModels.size) : "";
    const errorRawResponse = result?.data || {
      error: {
        message: errMsg,
        code: (result as { error?: { code?: string } } | null)?.error?.code,
      },
    };
    patchAssistant(assistantId, {
      content: `**Error:** ${friendlyError(errMsg)}${triedNote}`,
      isStreaming: false,
      model: cursor.id,
      rawRequest: makeBaseReq(ctx, cursor.id, false),
      rawResponse: errorRawResponse,
    });
    ctx.setLoading(false);
    return;
  }

  const rawMsg = result.data?.choices?.[0]?.message;
  const content = rawMsg?.content || "";
  const thinkingContent =
    ((rawMsg as Record<string, unknown> | undefined)?.thinking as string) || "";
  const images = extractMediaUrls(rawMsg?.images);
  const videos = extractMediaUrls(rawMsg?.videos);
  const hasMedia = images.length > 0 || videos.length > 0;
  patchAssistant(assistantId, {
    content,
    thinking: thinkingContent,
    images: images.length > 0 ? images : undefined,
    videos: videos.length > 0 ? videos : undefined,
    isStreaming: false,
  });

  const latencyMs = Date.now() - ctx.startTime;
  const pistachio = result.data?._pistachio;
  const sources = extractSources(content);

  patchAssistant(assistantId, {
    content: content || (hasMedia ? "" : "No response"),
    images: images.length > 0 ? images : undefined,
    videos: videos.length > 0 ? videos : undefined,
    model: ctx.selectedModel,
    latencyMs,
    isStreaming: false,
    rawRequest: makeBaseReq(ctx, cursor.id, false),
    rawResponse: result.data,
    sources: sources.length > 0 ? sources : undefined,
    tokens: usageToTokens(result.data?.usage),
    meta: pistachioToMeta(pistachio),
  });
}

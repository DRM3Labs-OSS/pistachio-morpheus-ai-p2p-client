/**
 * Chat API — OpenAI-compatible chat completions (streaming + non-streaming)
 */

import type { ApiResponse, SSEEvent } from "../../../types";
import { fetchApi } from "../base";

export interface ChatRequest {
  messages: Array<{ role: "system" | "user" | "assistant"; content: string }>;
  model?: string;
  temperature?: number;
  max_tokens?: number;
  stream?: boolean;
  modalities?: string[];
  image_config?: Record<string, unknown>;
  session_id?: string;
}

/** Extract safe image/video URLs (`data:image/`, `data:video/`, `https://`, `http://`)
 *  from OpenAI / OpenRouter multimodal attachment arrays. */
export function extractMediaUrls(items: unknown): string[] {
  if (!Array.isArray(items)) return [];
  const urls: string[] = [];
  for (const item of items) {
    let raw: string | undefined;
    if (typeof item === "string") {
      raw = item;
    } else if (item && typeof item === "object") {
      const obj = item as Record<string, unknown>;
      const imgObj = obj.image_url as Record<string, unknown> | undefined;
      const vidObj = obj.video_url as Record<string, unknown> | undefined;
      if (typeof imgObj?.url === "string") raw = imgObj.url;
      else if (typeof vidObj?.url === "string") raw = vidObj.url;
      else if (typeof obj.url === "string") raw = obj.url;
      else if (typeof obj.b64_json === "string") {
        raw = `data:image/png;base64,${obj.b64_json}`;
      }
    }
    if (
      raw &&
      (raw.startsWith("data:image/") ||
        raw.startsWith("data:video/") ||
        raw.startsWith("https://") ||
        raw.startsWith("http://"))
    ) {
      urls.push(raw);
    }
  }
  return urls;
}

export interface ChatResponse {
  id: string;
  object: string;
  created: number;
  model: string;
  choices: Array<{
    index: number;
    message: {
      role: string;
      content: string;
      images?: unknown[];
      videos?: unknown[];
    };
    finish_reason: string;
  }>;
  usage: {
    prompt_tokens: number;
    completion_tokens: number;
    total_tokens: number;
  };
  _pistachio?: {
    session_id?: string;
    provider?: string;
    stake_mor?: string;
    model?: string;
    wallet?: string;
    trace_id?: string;
    latency_ms?: number;
  };
}

export const chatApi = {
  send: async (request: ChatRequest): Promise<ApiResponse<ChatResponse>> => {
    return fetchApi<ChatResponse>("/v1/chat/completions", {
      method: "POST",
      body: JSON.stringify({ ...request, stream: false }),
      timeout: 120000,
    });
  },

  stream: async function* (
    request: ChatRequest,
    signal?: AbortSignal,
  ): AsyncGenerator<SSEEvent, void, unknown> {
    let response: Response;
    try {
      const { getGatewayKey } = await import("../base");
      const streamHeaders: Record<string, string> = {
        "Content-Type": "application/json",
      };
      const gk = getGatewayKey();
      if (gk) streamHeaders["Authorization"] = `Bearer ${gk}`;

      response = await fetch("/inference/v1/chat/completions", {
        method: "POST",
        headers: streamHeaders,
        body: JSON.stringify({ ...request, stream: true }),
        signal,
      });
    } catch (fetchError) {
      const message =
        fetchError instanceof Error ? fetchError.message : "Network error";
      if (message.includes("abort")) {
        yield {
          type: "error",
          code: "aborted",
          message: "Request was cancelled",
        };
      } else {
        yield {
          type: "error",
          code: "network",
          message: `Connection failed: ${message}`,
        };
      }
      return;
    }

    if (!response.ok) {
      let errorMsg = `HTTP ${response.status}`;
      try {
        const errorBody = await response.text();
        if (errorBody) {
          try {
            const errorJson = JSON.parse(errorBody);
            errorMsg =
              (typeof errorJson.error === "string"
                ? errorJson.error
                : errorJson.error?.message) ||
              errorJson.message ||
              errorMsg;
          } catch {
            errorMsg = errorBody.slice(0, 200);
          }
        }
      } catch {
        /* ignore */
      }
      yield { type: "error", code: "http", message: errorMsg };
      return;
    }

    const reader = response.body?.getReader();
    if (!reader) {
      yield { type: "error", code: "no_body", message: "No response body" };
      return;
    }

    const decoder = new TextDecoder();
    let buffer = "";

    try {
      while (true) {
        const { done, value } = await reader.read();
        if (done) break;

        buffer += decoder.decode(value, { stream: true });
        const lines = buffer.split("\n");
        buffer = lines.pop() || "";

        for (const line of lines) {
          if (line.startsWith("data: ")) {
            const data = line.slice(6).trim();
            if (data === "[DONE]") {
              yield { type: "done", finishReason: "stop" };
              return;
            }
            try {
              const chunk = JSON.parse(data);
              if (chunk.error) {
                const errObj = chunk.error;
                const errMsg =
                  typeof errObj === "string"
                    ? errObj
                    : errObj?.message
                      ? String(errObj.message)
                      : JSON.stringify(errObj);
                yield { type: "error", code: "api", message: errMsg };
                return;
              }
              if (chunk._pistachio) {
                yield {
                  type: "meta" as const,
                  pistachio: chunk._pistachio,
                  usage: chunk.usage,
                };
                continue;
              }
              const delta = chunk.choices?.[0]?.delta;
              if (delta?.thinking) {
                yield { type: "thinking", content: delta.thinking };
              }
              if (delta?.content) {
                yield { type: "content", content: delta.content };
              }
              const deltaImages = extractMediaUrls(delta?.images);
              const deltaVideos = extractMediaUrls(delta?.videos);
              if (deltaImages.length > 0 || deltaVideos.length > 0) {
                yield {
                  type: "media",
                  ...(deltaImages.length > 0 ? { images: deltaImages } : {}),
                  ...(deltaVideos.length > 0 ? { videos: deltaVideos } : {}),
                };
              }
            } catch (parseErr) {
              if (
                data.includes("error") ||
                data.includes("failed") ||
                data.includes("Parse response")
              ) {
                yield {
                  type: "error",
                  code: "parse_error",
                  message: data.slice(0, 300),
                };
                return;
              }
            }
          }
        }
      }
      if (buffer.trim()) {
        const remaining = buffer.trim();
        if (remaining.startsWith("data: ")) {
          const data = remaining.slice(6).trim();
          if (data !== "[DONE]") {
            try {
              const chunk = JSON.parse(data);
              if (chunk.error) {
                const errObj = chunk.error;
                const errMsg =
                  typeof errObj === "string"
                    ? errObj
                    : errObj?.message
                      ? String(errObj.message)
                      : JSON.stringify(errObj);
                yield { type: "error", code: "api", message: errMsg };
                return;
              }
            } catch {
              if (data.includes("error") || data.includes("failed")) {
                yield {
                  type: "error",
                  code: "parse_error",
                  message: data.slice(0, 300),
                };
                return;
              }
            }
          }
        }
      }
    } catch (readError) {
      const message =
        readError instanceof Error ? readError.message : "Read error";
      if (!message.includes("abort")) {
        yield {
          type: "error",
          code: "stream",
          message: `Stream error: ${message}`,
        };
      }
    } finally {
      reader.releaseLock();
    }
  },
};

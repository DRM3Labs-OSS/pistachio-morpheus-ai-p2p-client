/**
 * Pistachio - API Client Base
 *
 * Shared fetch helper, plane routing, and constants used by all domain modules.
 */

import type { ApiResponse } from "../../types";

// Detect if we're in a Tauri desktop webview (loaded from bundled files, not from the server).
// Only Tauri needs an explicit API_BASE — everywhere else (localhost, hosted gateway, any domain),
// the UI is served by the pistachio binary itself, so relative URLs work.
const isTauri =
  typeof window !== "undefined" &&
  (window.location.protocol === "tauri:" ||
    window.location.protocol === "asset:" ||
    !!(window as any).__TAURI__);
export const API_BASE = isTauri ? "http://localhost:19377" : "";

/** In-memory API key for gateway auth. Set via setGatewayKey(). Never stored to disk. */
let gatewayApiKey: string | null = null;

export function setGatewayKey(key: string | null) {
  gatewayApiKey = key;
}
export function getGatewayKey(): string | null {
  return gatewayApiKey;
}

/** Default timeout for API calls (15 seconds — session pool lock can be contended during background refresh) */
export const DEFAULT_TIMEOUT_MS = 15000;

/** Get the current plane prefix for API calls based on viewMode.
 * Inference routes: /inference/...
 * Admin routes: /admin/...
 * This allows edge gateways to block /admin/* for inference-only deploys.
 */
export function getPlane(): "admin" | "inference" {
  // Dynamic import from store would create circular deps, so read from a simple global
  return (window as any).__drm3_view_mode || "admin";
}

/** Auto-prefix API endpoints with the correct plane.
 * All endpoints are prefixed — no legacy unprefixed routes.
 * Admin endpoints (/api/sessions, /api/wallet, etc.) → /admin/api/...
 * Inference endpoints (/v1/chat, /api/models, /health) → /inference/...
 * Auth/me → uses current plane prefix
 */
export function prefixEndpoint(endpoint: string): string {
  const plane = getPlane();

  // Already-prefixed endpoints pass through unchanged. Lets callers address
  // a plane explicitly (v0.11.19 Models page uses `/admin/api/models`).
  if (endpoint.startsWith("/admin/") || endpoint.startsWith("/inference/")) {
    return endpoint;
  }

  // Admin-only endpoints — always /admin/*
  if (
    endpoint.startsWith("/api/sessions") ||
    endpoint.startsWith("/api/wallet") ||
    endpoint.startsWith("/api/pricing") ||
    endpoint.startsWith("/api/logs") ||
    endpoint.startsWith("/api/marketplace") ||
    endpoint.startsWith("/api/plan") ||
    endpoint.startsWith("/api/database") ||
    endpoint.startsWith("/api/model-health") ||
    endpoint.startsWith("/api/preferences") ||
    endpoint.startsWith("/api/templates") ||
    endpoint.startsWith("/api/cache") ||
    endpoint.startsWith("/api/update") ||
    endpoint.startsWith("/catalog/") ||
    endpoint.startsWith("/ws/logs")
  ) {
    return `/admin${endpoint}`;
  }

  // Inference endpoints — always /inference/*
  if (
    endpoint.startsWith("/v1/chat") ||
    endpoint.startsWith("/api/models") ||
    endpoint.startsWith("/api/sdk/") ||
    endpoint.startsWith("/api/mor/") ||
    endpoint === "/health"
  ) {
    return `/inference${endpoint}`;
  }

  // Auth and other endpoints — use current plane
  if (endpoint.startsWith("/api/auth")) {
    return `/${plane}${endpoint}`;
  }

  // Everything else — prefix with current plane
  return `/${plane}${endpoint}`;
}

export async function fetchApi<T>(
  endpoint: string,
  options?: RequestInit & { timeout?: number },
): Promise<ApiResponse<T>> {
  const timeout = options?.timeout ?? DEFAULT_TIMEOUT_MS;
  const controller = new AbortController();
  const timeoutId = setTimeout(() => controller.abort(), timeout);
  const prefixedEndpoint = prefixEndpoint(endpoint);

  // If the caller supplied an external signal (e.g. stop button), abort our
  // controller when theirs fires so the in-flight fetch is cancelled immediately.
  const externalSignal = options?.signal;
  if (externalSignal) {
    if (externalSignal.aborted) {
      clearTimeout(timeoutId);
      return { ok: false, error: "Aborted" };
    }
    const onAbort = () => controller.abort();
    externalSignal.addEventListener("abort", onAbort, { once: true });
    controller.signal.addEventListener(
      "abort",
      () => externalSignal.removeEventListener("abort", onAbort),
      { once: true },
    );
  }

  try {
    const authHeaders: Record<string, string> = {};
    if (gatewayApiKey) authHeaders["Authorization"] = `Bearer ${gatewayApiKey}`;

    const {
      headers: callerHeaders,
      signal: _callerSignal,
      ...restOptions
    } = options ?? {};
    const response = await fetch(`${API_BASE}${prefixedEndpoint}`, {
      ...restOptions,
      headers: {
        "Content-Type": "application/json",
        ...authHeaders,
        ...(callerHeaders as Record<string, string>),
      },
      signal: controller.signal,
    });

    clearTimeout(timeoutId);

    if (!response.ok) {
      const errorText = await response.text();
      try {
        const parsed = JSON.parse(errorText);
        const msg = parsed?.error?.message || parsed?.message || parsed?.error;
        if (typeof msg === "string")
          return { ok: false, error: msg, data: parsed };
        return {
          ok: false,
          error: errorText || `HTTP ${response.status}`,
          data: parsed,
        };
      } catch {
        /* not JSON, use raw text */
      }
      return { ok: false, error: errorText || `HTTP ${response.status}` };
    }

    const data = await response.json();
    return { ok: true, data };
  } catch (error) {
    clearTimeout(timeoutId);
    if (error instanceof Error && error.name === "AbortError") {
      if (externalSignal?.aborted) return { ok: false, error: "Aborted" };
      return { ok: false, error: `Request timed out after ${timeout}ms` };
    }
    return {
      ok: false,
      error: error instanceof Error ? error.message : "Unknown error",
    };
  }
}

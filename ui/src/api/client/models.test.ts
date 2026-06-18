/**
 * Pins the single-endpoint behavior of `modelsApi.getAll`.
 *
 * Shipped in v0.11.19: the previous three-way merge across `/catalog/models`,
 * `/api/models`, and `/health` was collapsed into a thin wrapper over
 * `/admin/api/models`. This test guards against regression to the fan-out
 * pattern and to the `uncataloguedModelSpec` placeholder fallback.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

// Route all API calls to /admin plane so `prefixEndpoint` produces
// /admin/api/models (the one endpoint we want to see hit).
(globalThis as unknown as { window: Record<string, unknown> }).window = {
  __drm3_view_mode: "admin",
  location: { protocol: "http:" },
};

import { modelsApi } from "./models";

/** Shape emitted by the backend `/admin/api/models` handler (see src/routes/models.rs). */
const ADMIN_MODELS_RESPONSE = {
  object: "list",
  data: [
    {
      id: "qwen3-235b",
      displayName: "Qwen 3 235B",
      contextWindow: 128000,
      maxOutput: 8192,
      capabilities: ["structured_output", "reasoning"],
      modes: ["chat"],
      contextTier: "massive",
      speedTier: "quality",
      lanes: 22,
      status: "available",
      provider: "provider-abc-123",
      providerEndpoint: "https://example.invalid/v1",
      providerBlocked: false,
    },
    {
      id: "llama-3.3-70b",
      displayName: "Llama 3.3 70B",
      contextWindow: 64000,
      maxOutput: 4096,
      capabilities: ["structured_output", "reasoning", "code"],
      modes: ["chat"],
      contextTier: "large",
      speedTier: "balanced",
      lanes: 1,
      status: "available",
      provider: null,
      providerEndpoint: null,
      providerBlocked: false,
    },
    {
      id: "glm-4.7-flash",
      displayName: "GLM 4.7 Flash",
      contextWindow: 128000,
      maxOutput: 4096,
      capabilities: ["structured_output", "multilingual"],
      modes: ["chat"],
      contextTier: "massive",
      speedTier: "fast",
      lanes: 0,
      status: "no_session",
      provider: null,
      providerEndpoint: null,
      providerBlocked: false,
    },
  ],
  totalSessions: 23,
  totalLanes: 23,
  availableLanes: 23,
  syncedBlock: 12345678,
  blocksBehind: 0,
};

describe("modelsApi.getAll (v0.11.19 single-endpoint shape)", () => {
  let fetchMock: ReturnType<typeof vi.fn>;

  beforeEach(() => {
    fetchMock = vi.fn(async (input: RequestInfo | URL) => {
      const url = typeof input === "string" ? input : input.toString();
      if (url.includes("/admin/api/models")) {
        return new Response(JSON.stringify(ADMIN_MODELS_RESPONSE), {
          status: 200,
          headers: { "Content-Type": "application/json" },
        });
      }
      // Any other endpoint must not be hit by the new wrapper.
      throw new Error(`Unexpected fetch to ${url}`);
    });
    globalThis.fetch = fetchMock as unknown as typeof globalThis.fetch;
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("returns every model from /admin/api/models", async () => {
    const result = await modelsApi.getAll();
    expect(result.ok).toBe(true);
    if (!result.ok || !result.data) return;
    expect(result.data).toHaveLength(ADMIN_MODELS_RESPONSE.data.length);
    const ids = result.data.map((m) => m.id).sort();
    expect(ids).toEqual(["glm-4.7-flash", "llama-3.3-70b", "qwen3-235b"]);
  });

  it("makes exactly one fetch (no three-way merge)", async () => {
    await modelsApi.getAll();
    expect(fetchMock).toHaveBeenCalledTimes(1);
    const url = fetchMock.mock.calls[0][0] as string;
    expect(url).toContain("/admin/api/models");
    expect(url).not.toContain("/catalog/models");
    expect(url).not.toContain("/health");
  });

  it('never surfaces the "not in catalog" placeholder', async () => {
    const result = await modelsApi.getAll();
    expect(result.ok).toBe(true);
    if (!result.ok || !result.data) return;
    for (const m of result.data) {
      expect(m.note ?? "").not.toContain("Not in catalog");
    }
  });
});

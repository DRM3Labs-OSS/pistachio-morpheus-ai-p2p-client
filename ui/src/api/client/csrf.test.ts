/**
 * The dashboard sends the server's CSRF token on every admin write.
 *
 * The server refuses a write to the wallet, session, withdraw and plan doors
 * without the X-Pistachio-CSRF header (src/serve/csrf.rs). These tests pin
 * that `fetchApi` and `csrfHeaders` read the token from GET /admin/api/csrf
 * and send it, and that reads and inference calls do not.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

(globalThis as unknown as { window: Record<string, unknown> }).window = {
  __drm3_view_mode: "admin",
  location: { protocol: "http:" },
};

import { fetchApi, setGatewayKey } from "./base";
import { CSRF_HEADER, CSRF_TOKEN_PATH, csrfHeaders, isAdminWrite } from "./csrf";

const TOKEN = "ab".repeat(32);

type Call = { url: string; init?: RequestInit };

function stubFetch(tokenStatus = 200) {
  const calls: Call[] = [];
  const fetchMock = vi.fn(async (url: string, init?: RequestInit) => {
    calls.push({ url, init });
    if (url === CSRF_TOKEN_PATH) {
      return new Response(JSON.stringify({ token: TOKEN }), {
        status: tokenStatus,
        headers: { "Content-Type": "application/json" },
      });
    }
    return new Response(JSON.stringify({ ok: true }), {
      status: 200,
      headers: { "Content-Type": "application/json" },
    });
  });
  globalThis.fetch = fetchMock as unknown as typeof fetch;
  return calls;
}

function headerOf(call: Call, name: string): string | undefined {
  const headers = (call.init?.headers ?? {}) as Record<string, string>;
  return headers[name];
}

describe("admin write token", () => {
  const realFetch = globalThis.fetch;
  beforeEach(() => setGatewayKey(null));
  afterEach(() => {
    globalThis.fetch = realFetch;
    setGatewayKey(null);
  });

  it("fetchApi sends the token on each guarded door", async () => {
    const doors: Array<[string, string, string]> = [
      ["/api/plan/start", "POST", "/admin/api/plan/start"],
      ["/api/sessions", "POST", "/admin/api/sessions"],
      ["/api/sessions/0xabc", "DELETE", "/admin/api/sessions/0xabc"],
      ["/api/sessions/close-expired", "POST", "/admin/api/sessions/close-expired"],
      ["/api/wallet/withdraw-stakes", "POST", "/admin/api/wallet/withdraw-stakes"],
      ["/admin/api/operations/reclaim", "POST", "/admin/api/operations/reclaim"],
    ];
    for (const [endpoint, method, url] of doors) {
      const calls = stubFetch();
      const result = await fetchApi(endpoint, { method });
      expect(result.ok).toBe(true);
      expect(calls.map((c) => c.url)).toEqual([CSRF_TOKEN_PATH, url]);
      expect(headerOf(calls[1], CSRF_HEADER)).toBe(TOKEN);
      expect(calls[1].init?.method).toBe(method);
    }
  });

  it("fetchApi sends no token on a read or an inference call", async () => {
    for (const [endpoint, method] of [
      ["/api/sessions", "GET"],
      ["/api/plan", undefined],
      ["/v1/chat/completions", "POST"],
    ] as const) {
      const calls = stubFetch();
      await fetchApi(endpoint, method ? { method } : undefined);
      expect(calls).toHaveLength(1);
      expect(calls[0].url).not.toBe(CSRF_TOKEN_PATH);
      expect(headerOf(calls[0], CSRF_HEADER)).toBeUndefined();
    }
  });

  it("the token read carries the gateway key when one is set", async () => {
    setGatewayKey("pst_test");
    const calls = stubFetch();
    await fetchApi("/api/plan/start", { method: "POST" });
    expect(calls[0].url).toBe(CSRF_TOKEN_PATH);
    expect(headerOf(calls[0], "Authorization")).toBe("Bearer pst_test");
  });

  it("csrfHeaders covers the raw fetch callers (wallet key, template activate)", async () => {
    let calls = stubFetch();
    expect(await csrfHeaders("/admin/api/setup/private-key", "POST")).toEqual({
      [CSRF_HEADER]: TOKEN,
    });
    expect(calls[0].url).toBe(CSRF_TOKEN_PATH);

    calls = stubFetch();
    expect(
      await csrfHeaders("http://localhost:19377/admin/api/templates/t1/activate?x=1", "post"),
    ).toEqual({ [CSRF_HEADER]: TOKEN });

    calls = stubFetch();
    expect(await csrfHeaders("/admin/api/wallet", "GET")).toEqual({});
    expect(calls).toHaveLength(0);
  });

  it("a token the server will not give means no header, and the write still goes", async () => {
    const calls = stubFetch(403);
    const result = await fetchApi("/api/plan/start", { method: "POST" });
    expect(result.ok).toBe(true);
    expect(headerOf(calls[1], CSRF_HEADER)).toBeUndefined();
  });

  it("isAdminWrite names admin writes only", () => {
    expect(isAdminWrite("/admin/api/plan/start", "POST")).toBe(true);
    expect(isAdminWrite("/admin/api/sessions/1", "delete")).toBe(true);
    expect(isAdminWrite("/admin/api/sessions", "GET")).toBe(false);
    expect(isAdminWrite("/admin/api/sessions")).toBe(false);
    expect(isAdminWrite("/inference/v1/chat/completions", "POST")).toBe(false);
  });
});

/**
 * Pistachio - admin write token (CSRF)
 *
 * The server refuses a write to the doors that move the wallet (set or clear
 * the wallet key, open or close sessions, withdraw stakes, start the plan)
 * unless it carries the X-Pistachio-CSRF header. The token is made fresh each
 * time the server starts and is readable only from the dashboard's own origin
 * (GET /admin/api/csrf).
 *
 * The token is read again before each admin write and never stored: a server
 * restart makes a new one, and a stored copy would go stale.
 */

export const CSRF_HEADER = "X-Pistachio-CSRF";
export const CSRF_TOKEN_PATH = "/admin/api/csrf";

const SAFE_METHODS = new Set(["GET", "HEAD", "OPTIONS"]);

/** Whether a request to `path` with `method` is an admin write. */
export function isAdminWrite(path: string, method?: string): boolean {
  const m = (method ?? "GET").toUpperCase();
  return !SAFE_METHODS.has(m) && path.startsWith("/admin/api/");
}

/** Read this server's token. Returns null when the server does not answer. */
export async function fetchCsrfToken(
  authHeaders: Record<string, string> = {},
  signal?: AbortSignal,
): Promise<string | null> {
  try {
    const resp = await fetch(CSRF_TOKEN_PATH, {
      headers: { Accept: "application/json", ...authHeaders },
      credentials: "same-origin",
      cache: "no-store",
      signal,
    });
    if (!resp.ok) return null;
    const body = await resp.json();
    return typeof body?.token === "string" ? body.token : null;
  } catch {
    return null;
  }
}

/**
 * The header to add to a request: the token for an admin write, nothing for
 * anything else. A path may carry a query string or a full same-origin URL.
 */
export async function csrfHeaders(
  path: string,
  method?: string,
  authHeaders: Record<string, string> = {},
  signal?: AbortSignal,
): Promise<Record<string, string>> {
  const pathname = path.replace(/^https?:\/\/[^/]+/, "").split("?")[0];
  if (!isAdminWrite(pathname, method)) return {};
  const token = await fetchCsrfToken(authHeaders, signal);
  return token ? { [CSRF_HEADER]: token } : {};
}

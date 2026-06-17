/**
 * Tauri updater glue.
 *
 * The React UI is shared between (a) the Tauri desktop webview and (b) any
 * regular browser hitting the SDK's HTTP server. Tauri APIs only exist in
 * case (a). All access goes through these guarded helpers — they return
 * `null`/`false`/throw informative errors on a non-Tauri page, so callers
 * can fall back to the curl install path.
 */

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
    __TAURI__?: unknown;
  }
}

export function isTauri(): boolean {
  return (
    typeof window !== "undefined" &&
    (window.__TAURI_INTERNALS__ !== undefined || window.__TAURI__ !== undefined)
  );
}

export interface TauriUpdateInfo {
  version: string;
  currentVersion: string;
  date?: string;
  body?: string;
}

/**
 * Probe the Tauri updater. Resolves to update info if a newer version is
 * advertised by the manifest, `null` if up-to-date, throws on transport or
 * signature errors so the caller can surface them.
 */
export async function checkTauriUpdate(): Promise<TauriUpdateInfo | null> {
  if (!isTauri())
    throw new Error("Not running inside the Pistachio desktop app");
  const { check } = await import("@tauri-apps/plugin-updater");
  const update = await check();
  if (!update) return null;
  return {
    version: update.version,
    currentVersion: update.currentVersion,
    date: update.date,
    body: update.body,
  };
}

export interface DownloadProgress {
  /** Bytes downloaded so far. */
  downloaded: number;
  /** Total bytes (may be undefined until the first chunk reports content-length). */
  contentLength?: number;
}

/**
 * Download + install the available update, then relaunch the app.
 * `onProgress` is called as bytes arrive. Throws on signature failure or
 * network error.
 */
export async function installTauriUpdate(
  onProgress?: (p: DownloadProgress) => void,
): Promise<void> {
  if (!isTauri())
    throw new Error("Not running inside the Pistachio desktop app");
  const { check } = await import("@tauri-apps/plugin-updater");
  const { relaunch } = await import("@tauri-apps/plugin-process");
  const update = await check();
  if (!update) throw new Error("No update available");

  let downloaded = 0;
  let contentLength: number | undefined;
  await update.downloadAndInstall((event) => {
    if (event.event === "Started") {
      contentLength = event.data.contentLength;
      downloaded = 0;
      onProgress?.({ downloaded: 0, contentLength });
    } else if (event.event === "Progress") {
      downloaded += event.data.chunkLength;
      onProgress?.({ downloaded, contentLength });
    } else if (event.event === "Finished") {
      onProgress?.({ downloaded: contentLength ?? downloaded, contentLength });
    }
  });

  await relaunch();
}

/** Shared types + helpers for UpdateModal. */
import type { DownloadProgress } from "../../lib/tauriUpdater";

export type InstallState =
  | { kind: "idle" }
  | { kind: "installing"; progress: DownloadProgress }
  | { kind: "installing-cli" }
  | { kind: "restarting" }
  | { kind: "cli-done"; output: string }
  | { kind: "failed"; message: string };

export function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / 1024 / 1024).toFixed(1)} MB`;
}

export const FALLBACK_CMD = "brew upgrade --cask pistachio-desktop";

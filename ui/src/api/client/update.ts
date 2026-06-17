/**
 * Pistachio - Self-update API client.
 *
 * Backed by /admin/api/update/* on the in-process Pistachio server. Only
 * useful for the local CLI install; the Tauri desktop app uses its own
 * updater plugin (see ui/src/lib/tauriUpdater.ts).
 */

import type { ApiResponse } from "../../types";
import { fetchApi } from "./base";

export type InstallMethod = "tauri" | "brew" | "direct" | "unknown";

export interface UpdateContext {
  method: InstallMethod;
  binary_path: string | null;
  current_version: string;
  supports_in_app_install: boolean;
  manual_command: string;
}

export interface InstallResult {
  method: InstallMethod;
  stdout: string;
  stderr: string;
  restart_required: boolean;
}

export const updateApi = {
  getContext: (): Promise<ApiResponse<UpdateContext>> =>
    fetchApi<UpdateContext>("/api/update/context"),

  install: (): Promise<ApiResponse<InstallResult>> =>
    fetchApi<InstallResult>("/api/update/install", {
      method: "POST",
      timeout: 300_000,
    }),
};

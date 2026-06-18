/**
 * Pistachio - Models API Client (v0.11.19 single-endpoint collapse).
 *
 * The UI's Models page now reads a single authoritative source:
 * `/admin/api/models`. The backend merges static catalog metadata with
 * live chain overlay in one response. No more three-way merge across
 * `/catalog/models` + `/api/models` + `/health`; no more per-browser
 * reconciliation ladder that could render transient inconsistencies.
 *
 * See `docs/roadmap/shipped/pistachio-v0.11.19-catalog-cleanup.md` for
 * the rationale and the removed surface area.
 */

import type {
  ApiResponse,
  Capability,
  ContextTier,
  ModelMode,
  ModelSpec,
  SpeedTier,
} from "../../types";
import { fetchApi } from "./base";

// ============================================================================
// Backend response shape — emitted by src/routes/models.rs::models
// ============================================================================

/** One entry in the `/admin/api/models` response `data[]`. */
interface AdminModel {
  id: string;
  displayName: string;
  contextWindow?: number;
  contextLength?: number;
  maxOutput?: number;
  capabilities?: string[];
  modes?: string[];
  contextTier?: ContextTier;
  speedTier?: SpeedTier;
  note?: string;
  hidden?: boolean;
  // Runtime overlay (always present; values depend on live chain state).
  lanes: number;
  status: "available" | "provider_offline" | "no_session";
  provider?: string | null;
  providerEndpoint?: string | null;
  providerBlocked?: boolean;
  excluded?: boolean;
}

/** Top-level shape of the `/admin/api/models` response. */
interface AdminModelsResponse {
  object: "list";
  data: AdminModel[];
  totalSessions: number;
  totalLanes: number;
  availableLanes: number;
  syncedBlock: number;
  blocksBehind: number;
}

/** Convert backend admin-model shape into the UI's ModelSpec. */
function adminModelToSpec(m: AdminModel): ModelSpec {
  return {
    id: m.id,
    displayName: m.displayName || m.id,
    provider: "mor_gateway",
    contextWindow: m.contextWindow ?? m.contextLength ?? 128000,
    maxOutput: m.maxOutput ?? 4096,
    capabilities: (m.capabilities || []).filter(
      (c) => c !== "agents",
    ) as Capability[],
    modes: (m.modes || ["chat"]) as ModelMode[],
    contextTier: m.contextTier ?? "large",
    speedTier: m.speedTier ?? "balanced",
    costTier: "allotment",
    status:
      m.status === "available"
        ? "healthy"
        : m.status === "provider_offline"
          ? "degraded"
          : "unknown",
    lanes: m.lanes,
    note: m.note,
    hidden: m.hidden,
    providerCount: m.lanes,
    providerEndpoint: m.providerEndpoint ?? undefined,
    providerBlocked: m.providerBlocked,
    excluded: m.excluded,
  };
}

// ============================================================================
// Models API — one fetch, one mapping, one sort
// ============================================================================

export const modelsApi = {
  /**
   * Get all models from the backend's single authoritative endpoint.
   *
   * Backend merges static catalog metadata with live session / provider
   * overlay. Status values: `available`, `provider_offline`, `no_session`.
   */
  getAll: async (): Promise<ApiResponse<ModelSpec[]>> => {
    const result = await fetchApi<AdminModelsResponse>("/admin/api/models");
    if (!result.ok) return { ok: false, error: result.error };
    const models = (result.data?.data ?? []).map(adminModelToSpec);

    models.sort((a, b) => {
      const order: Record<string, number> = {
        healthy: 0,
        degraded: 1,
        unknown: 2,
        broken: 3,
      };
      const aOrder = order[a.status] ?? 2;
      const bOrder = order[b.status] ?? 2;
      if (aOrder !== bOrder) return aOrder - bOrder;
      return (a.displayName || a.id || "").localeCompare(
        b.displayName || b.id || "",
      );
    });

    return { ok: true, data: models };
  },
};

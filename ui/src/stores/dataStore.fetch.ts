/**
 * DataStore fetch core - the shared parallel-fetch + state-compute routine
 * used by both `refresh` (throttled background) and `forceRefresh` (post-mutation,
 * also pulls preferences). Extracted so the store file stays focused on wiring.
 *
 * Behavior is identical to the previous inline implementations: same endpoints,
 * same fallback-to-previous-state semantics, same lane derivation.
 */

import {
  modelsApi,
  walletApi,
  healthApi,
  sessionsApi,
  fetchApi,
} from "../api/client";
import type { ModelSpec, SessionInfo, WalletInfo } from "../types";
import { ensureSessionModels, deriveLanes, mergeStakesOnHold } from "./dataStore.helpers";

interface PrevState {
  models: ModelSpec[];
  sessions: SessionInfo[];
  wallet: WalletInfo | null;
}

export interface CoreFetchResult {
  health: unknown;
  models: ModelSpec[];
  sessions: SessionInfo[];
  wallet: WalletInfo | null;
  modelsWithLanes: ModelSpec[];
  totalLanes: number;
  stakedModelCount: number;
  /** present only when `withPrefs` was requested and the prefs read succeeded */
  autoReclaimEnabled?: boolean;
  /** present only on the throttled `refresh` path (force path preserved prior) */
  chainAccounting?: unknown;
}

/**
 * Fetch core data (health, models, wallet, sessions, stakes) in parallel and
 * compute the derived store slice. Falls back to `prev` values on per-endpoint
 * failure. `withPrefs` additionally reads /api/preferences and resolves the
 * auto-reclaim flag; `withAccounting` surfaces wallet accounting (refresh path).
 */
export async function fetchCoreData(
  prev: PrevState,
  opts: { withPrefs?: boolean; withAccounting?: boolean } = {},
): Promise<CoreFetchResult> {
  const base = [
    healthApi
      .check()
      .catch(() => ({ ok: false as const, error: "Health check failed" })),
    modelsApi
      .getAll()
      .catch(() => ({ ok: false as const, error: "Models failed" })),
    walletApi
      .getInfo()
      .catch(() => ({ ok: false as const, error: "Wallet failed" })),
    sessionsApi
      .getAll()
      .catch(() => ({ ok: false as const, error: "Sessions failed" })),
    walletApi
      .getStakesOnHold()
      .catch(() => ({ ok: false as const, error: "Stakes failed" })),
  ] as const;

  const prefsPromise = opts.withPrefs
    ? fetchApi<Record<string, string>>("/api/preferences").catch(() => ({
        ok: false as const,
        error: "Prefs failed",
      }))
    : Promise.resolve({ ok: false as const, error: "skipped" });

  const [
    healthResult,
    modelsResult,
    walletResult,
    sessionsResult,
    stakesResult,
    prefsResult,
  ] = await Promise.all([...base, prefsPromise]);

  const models =
    modelsResult.ok && modelsResult.data ? modelsResult.data : prev.models;
  const sessions =
    sessionsResult.ok && sessionsResult.data
      ? sessionsResult.data
      : prev.sessions;

  ensureSessionModels(models, sessions, false);
  const { totalLanes, modelsWithLanes } = deriveLanes(models, sessions);

  const walletData = mergeStakesOnHold(
    walletResult.ok ? (walletResult.data ?? null) : prev.wallet,
    stakesResult,
    prev.wallet,
  );

  const result: CoreFetchResult = {
    health: healthResult.ok ? (healthResult.data ?? null) : undefined,
    models,
    sessions,
    wallet: walletData,
    modelsWithLanes,
    totalLanes,
    stakedModelCount: sessions.length,
  };

  // Sentinel: caller distinguishes "fetch failed, keep prev health" from
  // "fetch ok, here's health". `undefined` health means keep previous.
  if (!healthResult.ok) result.health = undefined;

  if (opts.withAccounting) {
    result.chainAccounting =
      walletResult.ok && walletResult.data
        ? (walletResult.data.accounting ?? null)
        : undefined;
  }

  if (
    opts.withPrefs &&
    prefsResult.ok &&
    (prefsResult as { data?: Record<string, string> }).data
  ) {
    const ar = (prefsResult as { data: Record<string, string> }).data
      .auto_reclaim;
    result.autoReclaimEnabled = ar === undefined || ar === "true";
  }

  return result;
}

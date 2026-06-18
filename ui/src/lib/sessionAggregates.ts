/**
 * Session aggregates — the single source of truth for "how much MOR is
 * staked" and "how many sessions do I have" across the UI.
 *
 * All numbers derive from the sessions list returned by `/admin/api/sessions`.
 * Wallet balances (free MOR, ETH, stakes-on-hold) come from `/admin/api/wallet`;
 * session-derived numbers never do. This file exists to make that boundary
 * obvious: if a component reads session-aggregate from `wallet.*`, it's wrong.
 */

import type { SessionInfo } from "../types";

function parseStake(s: SessionInfo): number {
  // `stakeAmount` is formatted like "20.0000 MOR" or "20.0000 MOR/day"; sessionDetails
  // has raw numeric stake_mor per session.
  if (Array.isArray(s.sessionDetails) && s.sessionDetails.length > 0) {
    return s.sessionDetails.reduce(
      (sum, d) => sum + (parseFloat(d.stakeMor) || 0),
      0,
    );
  }
  const m = (s.stakeAmount || "").match(/([0-9]+\.?[0-9]*)/);
  return m ? parseFloat(m[1]) : 0;
}

/** Sum of MOR currently staked across all active sessions. */
export function totalStakedMor(sessions: SessionInfo[]): number {
  return sessions.reduce((sum, s) => sum + parseStake(s), 0);
}

/** Count of blockchain session rows across all active models. */
export function totalActiveSessions(sessions: SessionInfo[]): number {
  return sessions.reduce((sum, s) => sum + (s.sessions || 0), 0);
}

/** Unique-model count with at least one active session. */
export function stakedModelCount(sessions: SessionInfo[]): number {
  return sessions.filter((s) => (s.sessions || 0) > 0).length;
}

/** Inference-lane capacity (v0.11.9+ field); falls back to raw session count. */
export function totalInferenceLanes(sessions: SessionInfo[]): number {
  return sessions.reduce(
    (sum, s) => sum + (s.lanesUsable ?? s.sessions ?? 0),
    0,
  );
}

/** Human phrase like "2 staked sessions across 1 model". Empty string when zero. */
export function stakedSummary(sessions: SessionInfo[]): string {
  const n = totalActiveSessions(sessions);
  const m = stakedModelCount(sessions);
  if (n === 0) return "No staked sessions";
  return `${n} staked session${n === 1 ? "" : "s"} across ${m} model${m === 1 ? "" : "s"}`;
}

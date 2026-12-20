import { useMemo } from "react";
import type { ModelSpec } from "../../types";
import { useDataStore } from "../../stores/dataStore";

export interface ModelStakeInfo {
  // "Stake count" for the selector = usable lanes (inference-ready). Rows
  // whose sessions are only cooldown/in-use/no-endpoint report 0 and fall
  // into the "Not Staked" / "Syncing" sections rather than Active.
  getStakeCount: (model: ModelSpec) => number;
  getLiveCount: (model: ModelSpec) => number;
  getCooldown: (model: ModelSpec) => number;
  isModelBlocked: (model: ModelSpec) => boolean;
}

// Build stake count lookups from sessions (blockchain source of truth).
// Two distinct numbers:
//   - usableByModel: lanes inference would accept right now — this is
//     what drives the green badge + whether a row is selectable. Comes
//     from `lanesUsable` which the backend computes using the same
//     filter criteria as the inference failover loop (not in_use, past
//     cooldown, provider has a registered endpoint).
//   - cooldownByModel: minimum remaining cooldown across sessions in
//     the post-stake 30s sync window. Lets the dropdown render
//     "syncing (~Ns)" on a row that has no usable lanes yet but is
//     about to.
// The UI must never paint a row green when inference would reject it —
// the two data sources are now fed from the same place.
export function useModelStakeInfo(): ModelStakeInfo {
  // Get sessions from store (blockchain source of truth)
  const { sessions } = useDataStore();

  const { usableByModel, liveByModel, cooldownByModel } = useMemo(() => {
    const usable: Record<string, number> = {};
    const live: Record<string, number> = {};
    const cooldown: Record<string, number> = {};
    const bump = (map: Record<string, number>, key: string, n: number) => {
      if (!key) return;
      map[key] = (map[key] || 0) + n;
    };
    const bumpMin = (map: Record<string, number>, key: string, n: number) => {
      if (!key) return;
      if (n <= 0) return;
      map[key] = map[key] === undefined ? n : Math.min(map[key], n);
    };
    for (const s of sessions) {
      const liveCount = s.lanes;
      const usableCount = s.lanesUsable ?? s.lanes;
      const cooldownSecs = s.cooldownRemainingSecs ?? 0;
      const name = s.model;
      const lower = (name || "").toLowerCase();
      bump(live, name, liveCount);
      bump(usable, name, usableCount);
      bumpMin(cooldown, name, cooldownSecs);
      if (lower && lower !== name) {
        bump(live, lower, liveCount);
        bump(usable, lower, usableCount);
        bumpMin(cooldown, lower, cooldownSecs);
      }
    }
    return {
      usableByModel: usable,
      liveByModel: live,
      cooldownByModel: cooldown,
    };
  }, [sessions]);

  const getStakeCount = (model: ModelSpec): number => {
    return usableByModel[model.displayName] ?? usableByModel[model.id] ?? 0;
  };
  const getLiveCount = (model: ModelSpec): number => {
    return liveByModel[model.displayName] ?? liveByModel[model.id] ?? 0;
  };
  const getCooldown = (model: ModelSpec): number => {
    return cooldownByModel[model.displayName] ?? cooldownByModel[model.id] ?? 0;
  };

  // Check if model has a blocked provider - use session data as source of truth
  const isModelBlocked = (model: ModelSpec): boolean => {
    const session = sessions.find(
      (s) => s.model === model.displayName || s.model === model.id,
    );
    return session?.providerBlocked === true;
  };

  return { getStakeCount, getLiveCount, getCooldown, isModelBlocked };
}

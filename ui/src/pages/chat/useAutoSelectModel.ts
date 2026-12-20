import { useEffect } from "react";
import type { ModelSpec, SessionInfo } from "../../types";

/** Auto-selects the best available model whenever models/sessions change,
 *  unless the user has manually picked one. */
export function useAutoSelectModel(
  models: ModelSpec[],
  sessions: SessionInfo[],
  selectedModel: string,
  setSelectedModel: (id: string) => void,
  userTouched: React.MutableRefObject<boolean>,
) {
  useEffect(() => {
    if (userTouched.current) return;
    if (models.length === 0) return;

    const stakesByModel: Record<string, number> = {};
    for (const s of sessions) {
      stakesByModel[s.model] = (stakesByModel[s.model] || 0) + s.lanes;
      const lower = (s.model || "").toLowerCase();
      if (lower !== s.model)
        stakesByModel[lower] = (stakesByModel[lower] || 0) + s.lanes;
    }
    const getStakeCount = (model: { displayName: string; id: string }) =>
      stakesByModel[model.displayName] || stakesByModel[model.id] || 0;
    const isBlocked = (model: { displayName: string; id: string }) => {
      const session = sessions.find(
        (s) => s.model === model.displayName || s.model === model.id,
      );
      return session?.providerBlocked === true;
    };

    // Preferred: a staked + unblocked model.
    const working = models.filter((m) => getStakeCount(m) > 0 && !isBlocked(m));
    if (working.length > 0) {
      const sorted = [...working].sort(
        (a, b) => getStakeCount(b) - getStakeCount(a),
      );
      const best = sorted[0].id;
      if (!selectedModel || !working.some((m) => m.id === selectedModel)) {
        setSelectedModel(best);
      }
      return;
    }

    // Next: staked (even if blocked).
    const staked = models.filter((m) => getStakeCount(m) > 0);
    if (staked.length > 0) {
      const sorted = [...staked].sort((a, b) => {
        if (!isBlocked(a) && isBlocked(b)) return -1;
        if (isBlocked(a) && !isBlocked(b)) return 1;
        return getStakeCount(b) - getStakeCount(a);
      });
      if (!selectedModel || !staked.some((m) => m.id === selectedModel)) {
        setSelectedModel(sorted[0].id);
      }
      return;
    }

    // Fall-through: no staked sessions. Pick a healthy model so the UI isn't blank.
    if (!selectedModel) {
      const healthy = models.filter(
        (m) => m.status === "healthy" && !isBlocked(m),
      );
      setSelectedModel(healthy.length > 0 ? healthy[0].id : models[0].id);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [models, sessions, selectedModel]);
}

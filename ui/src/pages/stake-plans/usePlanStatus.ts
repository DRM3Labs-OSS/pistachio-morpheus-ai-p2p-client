import { useCallback, useEffect, useState } from "react";
import { planApi } from "../../api/client";
import type { BackendStatus } from "./types";

/**
 * Owns the backend plan status (polled every 5s), a 1s clock tick, the
 * "switching" busy flag, and the activate/stop actions.
 */
export function usePlanStatus() {
  const [now, setNow] = useState(Date.now());
  const [backend, setBackend] = useState<BackendStatus | null>(null);
  const [switching, setSwitching] = useState(false);

  const pollStatus = useCallback(async () => {
    const result = await planApi.getStatus();
    if (result.ok && result.data) {
      const incoming = result.data as unknown as BackendStatus;
      setBackend((prev) => {
        if (
          !incoming.isPlanPrimary &&
          incoming.log?.length === 0 &&
          prev?.log?.length
        ) {
          return {
            ...incoming,
            log: prev.log,
            modelStatuses: prev.modelStatuses?.length
              ? prev.modelStatuses
              : incoming.modelStatuses,
          };
        }
        return incoming;
      });
    }
  }, []);

  useEffect(() => {
    pollStatus();
    const interval = setInterval(pollStatus, 5000);
    return () => clearInterval(interval);
  }, [pollStatus]);

  useEffect(() => {
    const interval = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(interval);
  }, []);

  const switchPlan = useCallback(
    async (templateId: string) => {
      setSwitching(true);
      await fetch(`/admin/api/templates/${templateId}/activate`, {
        method: "POST",
      });
      await pollStatus();
      setSwitching(false);
    },
    [pollStatus],
  );

  const stopPlan = useCallback(async () => {
    setSwitching(true);
    await planApi.stop();
    await pollStatus();
    setSwitching(false);
  }, [pollStatus]);

  return {
    now,
    backend,
    switching,
    setSwitching,
    pollStatus,
    switchPlan,
    stopPlan,
  };
}

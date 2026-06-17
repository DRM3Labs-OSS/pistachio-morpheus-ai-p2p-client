import { useEffect, useState } from "react";
import type { ModelHealthStatus } from "./types";

/**
 * Polls /admin/api/model-health and builds two lookup maps used for status
 * dots: by model name, and by `provider|model` pair.
 */
export function useModelHealth() {
  const [healthMap, setHealthMap] = useState<Record<string, ModelHealthStatus>>(
    {},
  );
  const [healthByPair, setHealthByPair] = useState<
    Record<string, ModelHealthStatus>
  >({});

  useEffect(() => {
    const load = () => {
      fetch("/admin/api/model-health")
        .then((r) => r.json())
        .then((d: { models?: ModelHealthStatus[] }) => {
          const byModel: Record<string, ModelHealthStatus> = {};
          const byPair: Record<string, ModelHealthStatus> = {};
          for (const m of d.models || []) {
            const mk = m.model.toLowerCase();
            if (!byModel[mk] || m.last_tested_at > byModel[mk].last_tested_at) {
              byModel[mk] = m;
            }
            const pk = `${m.provider.toLowerCase()}|${mk}`;
            if (!byPair[pk] || m.last_tested_at > byPair[pk].last_tested_at) {
              byPair[pk] = m;
            }
          }
          setHealthMap(byModel);
          setHealthByPair(byPair);
        })
        .catch(() => {});
    };
    load();
    const iv = setInterval(load, 30000);
    return () => clearInterval(iv);
  }, []);

  return { healthMap, healthByPair };
}

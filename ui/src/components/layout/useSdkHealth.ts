import { useEffect, useState, useRef } from "react";
import { healthApi } from "../../api/client";

export type SdkStatus = "checking" | "online" | "degraded" | "offline";

// Track last successful API call globally (for debugging)
export let lastSuccessfulHealthCheck = 0;

/**
 * Polls the SDK health endpoint every 5s and derives a coarse status.
 * Mutates the exported `lastSuccessfulHealthCheck` timestamp on success.
 */
export function useSdkHealth(): SdkStatus {
  const [sdkStatus, setSdkStatus] = useState<SdkStatus>("checking");
  const consecutiveFailures = useRef(0);

  useEffect(() => {
    const checkHealth = async () => {
      try {
        const result = await healthApi.check();
        if (result.ok) {
          setSdkStatus("online");
          lastSuccessfulHealthCheck = Date.now();
          consecutiveFailures.current = 0;
        } else {
          consecutiveFailures.current++;
          if (consecutiveFailures.current >= 30) {
            setSdkStatus("offline");
          } else if (consecutiveFailures.current >= 20) {
            setSdkStatus("degraded");
          }
        }
      } catch {
        consecutiveFailures.current++;
        if (consecutiveFailures.current >= 30) {
          setSdkStatus("offline");
        } else if (consecutiveFailures.current >= 20) {
          setSdkStatus("degraded");
        }
      }
    };

    checkHealth();
    const interval = setInterval(checkHealth, 5000);
    return () => clearInterval(interval);
  }, []);

  return sdkStatus;
}

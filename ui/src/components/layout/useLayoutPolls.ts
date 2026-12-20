import { useEffect, useState } from "react";
import { fetchApi } from "../../api/client";

/**
 * Fetch token prices through the SDK backend (the SDK signs the chain request).
 * Polls every 5 minutes. The values are currently unused by the UI but the poll
 * is preserved verbatim from the original Layout.
 */
export function useTokenPrices() {
  const [, setMorPriceUsd] = useState<number>(0);
  const [, setEthPriceUsd] = useState<number>(0);

  useEffect(() => {
    const loadPrices = async () => {
      try {
        const resp = await fetch("/inference/api/mor/price");
        if (!resp.ok) return;
        const data = await resp.json();
        if (data.usd) setMorPriceUsd(data.usd);
        if (data.eth?.usd) setEthPriceUsd(data.eth.usd);
      } catch {}
    };
    loadPrices();
    const interval = setInterval(loadPrices, 300000); // every 5 min
    return () => clearInterval(interval);
  }, []);
}

/** Polls the telemetry summary every 30s, returning the total event count. */
export function useTelemetryCount(): number {
  const [telemetryCount, setTelemetryCount] = useState(0);
  useEffect(() => {
    const poll = () => {
      fetchApi<{ total_events: number }>("/api/telemetry/summary").then((r) => {
        if (r.ok && r.data) setTelemetryCount(r.data.total_events || 0);
      });
    };
    poll();
    const iv = setInterval(poll, 30000);
    return () => clearInterval(iv);
  }, []);
  return telemetryCount;
}

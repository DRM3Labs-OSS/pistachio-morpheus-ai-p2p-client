import { useState, useEffect } from "react";
import { API_BASE } from "../api/client/base";

interface Alert {
  id: string;
  severity: "info" | "warning" | "critical";
  title: string;
  message: string;
  age_secs: number;
}

export function AlertBanner() {
  const [alerts, setAlerts] = useState<Alert[]>([]);

  useEffect(() => {
    let active = true;
    const poll = async () => {
      try {
        const resp = await fetch(API_BASE + "/admin/api/alerts");
        if (resp.ok && active) {
          const data = await resp.json();
          if (Array.isArray(data)) setAlerts(data);
        }
      } catch {}
    };
    poll();
    const interval = setInterval(poll, 30_000);
    return () => {
      active = false;
      clearInterval(interval);
    };
  }, []);

  if (alerts.length === 0) return null;

  return (
    <div className="flex flex-col">
      {alerts.map((alert) => (
        <div
          key={alert.id}
          className={`px-4 py-3 border-b text-sm ${
            alert.severity === "critical"
              ? "bg-red-950/80 border-red-800/50 text-red-200"
              : alert.severity === "warning"
                ? "bg-amber-950/80 border-amber-800/50 text-amber-200"
                : "bg-blue-950/80 border-blue-800/50 text-blue-200"
          }`}
        >
          <div className="max-w-7xl mx-auto flex items-start gap-3">
            <span
              className={`mt-0.5 flex-shrink-0 font-mono text-xs font-bold tracking-widest ${
                alert.severity === "critical"
                  ? "text-red-400 animate-pulse"
                  : alert.severity === "warning"
                    ? "text-amber-400"
                    : "text-blue-400"
              }`}
            >
              {alert.severity === "critical"
                ? "CRITICAL"
                : alert.severity === "warning"
                  ? "WARNING"
                  : "INFO"}
            </span>
            <div className="min-w-0">
              <span className="font-semibold">{alert.title}</span>
              <span className="mx-2 opacity-40">|</span>
              <span className="opacity-80">{alert.message}</span>
            </div>
          </div>
        </div>
      ))}
    </div>
  );
}

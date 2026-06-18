import { useEffect, useState } from "react";
import { Card, CardContent, CardHeader } from "../../components/Card";
import type { EndpointStatsEntry } from "./types";

// ── Provider Health ───────────────────────────────────────────────────

export function RpcHealth() {
  const [stats, setStats] = useState<EndpointStatsEntry[]>([]);

  useEffect(() => {
    const load = async () => {
      try {
        const res = await fetch("/admin/api/rpc/health");
        if (res.ok) setStats(await res.json());
      } catch {}
    };
    load();
    const iv = setInterval(load, 5000);
    return () => clearInterval(iv);
  }, []);

  if (stats.length === 0) return null;

  const shortEp = (url: string) => {
    try {
      return new URL(url).hostname;
    } catch {
      return url.slice(0, 40);
    }
  };

  return (
    <Card>
      <CardHeader
        title="Provider health"
        subtitle="Aggregated from call log since boot."
      />
      <CardContent>
        <div className="overflow-x-auto">
          <table className="w-full text-xs font-mono">
            <thead>
              <tr className="text-stone-400 border-b border-stone-800">
                <th className="text-left py-1.5 px-2 font-medium">Endpoint</th>
                <th className="text-right py-1.5 px-2 font-medium">Calls</th>
                <th className="text-right py-1.5 px-2 font-medium">OK</th>
                <th className="text-right py-1.5 px-2 font-medium">Errors</th>
                <th className="text-right py-1.5 px-2 font-medium">Error %</th>
                <th className="text-right py-1.5 px-2 font-medium">Avg ms</th>
              </tr>
            </thead>
            <tbody>
              {stats.map((s) => (
                <tr
                  key={s.endpoint}
                  className={`border-b border-stone-800/50 ${s.error_pct > 50 ? "bg-red-950/20" : ""}`}
                >
                  <td className="py-1.5 px-2 text-stone-200">
                    {shortEp(s.endpoint)}
                  </td>
                  <td className="py-1.5 px-2 text-right text-stone-300">
                    {s.total}
                  </td>
                  <td className="py-1.5 px-2 text-right text-green-400">
                    {s.ok}
                  </td>
                  <td className="py-1.5 px-2 text-right text-red-400">
                    {s.errors}
                  </td>
                  <td
                    className={`py-1.5 px-2 text-right font-bold ${s.error_pct > 50 ? "text-red-400" : s.error_pct > 10 ? "text-amber-400" : "text-green-400"}`}
                  >
                    {s.error_pct.toFixed(1)}%
                  </td>
                  <td className="py-1.5 px-2 text-right text-stone-300">
                    {s.avg_latency_ms}ms
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </CardContent>
    </Card>
  );
}

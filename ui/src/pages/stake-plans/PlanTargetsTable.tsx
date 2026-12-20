import { Card, CardContent, CardHeader } from "../../components/Card";
import type { ModelHealthStatus } from "./types";

interface PlanTarget {
  modelId: string;
  displayName: string;
  targetSessions: number;
  morPerSession: number;
  priority: number;
  provider?: string;
  providerEndpoint?: string;
}

interface ModelStatus {
  modelId: string;
  actualSessions: number;
  morCommitted: number;
}

interface LiveActual {
  modelId: string;
  actual: number;
  committed: number;
  provider: string | null;
  providerShort: string | null;
  avgDurationSecs?: number | null;
}

interface PlanTargetsTableProps {
  targets: PlanTarget[];
  modelStatuses: ModelStatus[];
  liveActuals: LiveActual[];
  healthMap: Record<string, ModelHealthStatus>;
  canaryByPair: Record<string, ModelHealthStatus>;
}

export function PlanTargetsTable({
  targets,
  modelStatuses,
  liveActuals,
  healthMap,
  canaryByPair,
}: PlanTargetsTableProps) {
  return (
    <Card>
      <CardHeader title="Plan Targets" subtitle={`${targets.length} models`} />
      <CardContent className="p-0">
        <div className="overflow-x-auto">
          <table className="w-full text-sm">
            <thead>
              <tr className="text-left text-xs text-stone-500 border-b border-stone-700">
                <th className="px-4 py-2">#</th>
                <th className="px-4 py-2">Model</th>
                <th className="px-4 py-2">Provider</th>
                <th className="px-4 py-2">Target</th>
                <th className="px-4 py-2">Actual</th>
                <th className="px-4 py-2">Need</th>
                <th className="px-4 py-2">MOR/Session</th>
                <th className="px-4 py-2">MOR Staked</th>
                <th
                  className="px-4 py-2"
                  title="Average duration of active sessions for this target"
                >
                  Per Session
                </th>
              </tr>
            </thead>
            <tbody>
              {targets.map((t) => {
                const status = modelStatuses.find(
                  (s) => s.modelId === t.modelId,
                );
                const live = liveActuals.find((a) => a.modelId === t.modelId);
                const actual = status?.actualSessions ?? (live?.actual || 0);
                const effectiveTarget =
                  (status as any)?.computedTarget ??
                  (status as any)?.targetSessions ??
                  t.targetSessions;
                const delta = effectiveTarget - actual;
                const committed =
                  status?.morCommitted ?? (live?.committed || 0);
                const secs = live?.avgDurationSecs ?? null;
                const est =
                  secs == null
                    ? "—"
                    : secs < 60
                      ? `${Math.round(secs)}s`
                      : secs < 3600
                        ? `${Math.round(secs / 60)}m`
                        : `${(secs / 3600).toFixed(1)}h`;
                const prov = live?.provider || null;
                const provShort = live?.providerShort || null;
                const modelKey = (t.modelId || "").toLowerCase();
                const pairKey = prov ? `${prov.toLowerCase()}|${modelKey}` : "";
                const h =
                  (pairKey ? canaryByPair[pairKey] : undefined) ||
                  healthMap[modelKey];
                const staleMs = h
                  ? Date.now() - new Date(h.last_tested_at).getTime()
                  : Infinity;
                const stale = staleMs > 3 * 86400_000;
                const dotColor =
                  !h || stale
                    ? "bg-stone-600"
                    : h.success_rate >= 0.9
                      ? "bg-green-500"
                      : h.success_rate >= 0.5
                        ? "bg-amber-400"
                        : "bg-red-500";
                const ago = h
                  ? staleMs < 60_000
                    ? "just now"
                    : staleMs < 3600_000
                      ? `${Math.floor(staleMs / 60_000)}m ago`
                      : staleMs < 86400_000
                        ? `${Math.floor(staleMs / 3600_000)}h ago`
                        : `${Math.floor(staleMs / 86400_000)}d ago`
                  : "";
                const dotTitle = !h
                  ? "No health data"
                  : stale
                    ? `Stale (last tested ${ago})`
                    : `${Math.round(h.success_rate * 100)}% success (last: ${ago})`;
                return (
                  <tr key={t.modelId} className="border-b border-stone-700/50">
                    <td className="px-4 py-2 text-stone-500 font-mono">
                      #{t.priority}
                    </td>
                    <td
                      className="px-4 py-2 text-white truncate max-w-[120px] sm:max-w-[180px]"
                      title={t.displayName}
                    >
                      <span className="inline-flex items-center gap-1.5">
                        <span
                          className={`inline-block w-2 h-2 rounded-sm flex-shrink-0 ${dotColor}`}
                          title={dotTitle}
                        />
                        {t.displayName}
                      </span>
                    </td>
                    <td
                      className="px-4 py-2 font-mono text-[11px]"
                      title={prov || t.provider || ""}
                    >
                      {prov ? (
                        <a
                          href={`https://basescan.org/address/${prov}`}
                          target="_blank"
                          rel="noopener noreferrer"
                          className="text-stone-300 hover:text-cyan-400 transition-colors"
                        >
                          {provShort || prov} ↗
                        </a>
                      ) : t.provider ? (
                        <span
                          className="text-cyan-400/70"
                          title={`Preferred: ${t.providerEndpoint || t.provider}`}
                        >
                          {t.providerEndpoint ||
                            `${t.provider.slice(0, 10)}...`}
                        </span>
                      ) : (
                        <span className="text-stone-500">auto</span>
                      )}
                    </td>
                    <td className="px-4 py-2 text-cyan-400 font-mono">
                      {effectiveTarget === 0 ? "MAX" : effectiveTarget}
                    </td>
                    <td
                      className={`px-4 py-2 font-mono ${actual >= effectiveTarget ? "text-green-400" : "text-amber-400"}`}
                    >
                      {actual}
                    </td>
                    <td
                      className={`px-4 py-2 font-mono font-bold ${
                        effectiveTarget === 0
                          ? "text-green-400"
                          : delta === 0
                            ? "text-green-400"
                            : delta > 0
                              ? "text-amber-400"
                              : "text-purple-400"
                      }`}
                    >
                      {effectiveTarget === 0
                        ? "✓"
                        : delta === 0
                          ? "✓"
                          : delta > 0
                            ? `${delta} more`
                            : `${Math.abs(delta)} over`}
                    </td>
                    <td className="px-4 py-2 text-green-400 font-mono">
                      {t.morPerSession}
                    </td>
                    <td className="px-4 py-2 text-green-400 font-mono">
                      {committed.toFixed(1)}
                    </td>
                    <td className="px-4 py-2 text-amber-400 font-mono">
                      {est}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </CardContent>
    </Card>
  );
}

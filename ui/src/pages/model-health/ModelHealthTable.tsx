import { Card, CardContent } from "../../components/Card";
import {
  shortAddress,
  statusColor,
  rateTextColor,
  formatDate,
} from "./helpers";
import type { HistogramRow, SortKey } from "./types";

interface StatsProps {
  totalModels: number;
  overallSuccessRate: number;
  avgLatency: number;
  totalInferences: number;
}

export function ModelHealthStats({
  totalModels,
  overallSuccessRate,
  avgLatency,
  totalInferences,
}: StatsProps) {
  return (
    <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
      <Card>
        <CardContent className="py-3">
          <div className="text-xs text-stone-500 mb-1">Total Models</div>
          <div className="text-xl font-bold text-white">{totalModels}</div>
        </CardContent>
      </Card>
      <Card>
        <CardContent className="py-3">
          <div className="text-xs text-stone-500 mb-1">
            Overall Success Rate
          </div>
          <div
            className={`text-xl font-bold ${totalModels > 0 ? rateTextColor(overallSuccessRate) : "text-stone-500"}`}
          >
            {totalModels > 0 ? `${(overallSuccessRate * 100).toFixed(1)}%` : "-"}
          </div>
        </CardContent>
      </Card>
      <Card>
        <CardContent className="py-3">
          <div className="text-xs text-stone-500 mb-1">Avg Latency</div>
          <div className="text-xl font-bold text-white">
            {avgLatency > 0
              ? `${Math.round(avgLatency).toLocaleString()}ms`
              : "-"}
          </div>
        </CardContent>
      </Card>
      <Card>
        <CardContent className="py-3">
          <div className="text-xs text-stone-500 mb-1">Total Inferences</div>
          <div className="text-xl font-bold text-white">
            {totalInferences.toLocaleString()}
          </div>
        </CardContent>
      </Card>
    </div>
  );
}

const COLUMNS: {
  key: SortKey;
  label: string;
  align: string;
  extra: string;
}[] = [
  { key: "model", label: "Model", align: "left", extra: "" },
  { key: "provider", label: "Provider", align: "left", extra: "" },
  { key: "total_tests", label: "Tests", align: "right", extra: "" },
  { key: "success_rate", label: "Success Rate", align: "left", extra: " w-44" },
  { key: "avg_latency", label: "Avg Latency", align: "right", extra: "" },
  { key: "first_tested", label: "First Tested", align: "right", extra: "" },
  { key: "last_tested", label: "Last Tested", align: "right", extra: " pr-4" },
];

interface TableProps {
  loading: boolean;
  rows: HistogramRow[];
  filtered: HistogramRow[];
  sortKey: SortKey;
  sortDir: "asc" | "desc";
  toggleSort: (key: SortKey) => void;
}

export function ModelHealthTable({
  loading,
  rows,
  filtered,
  sortKey,
  sortDir,
  toggleSort,
}: TableProps) {
  if (loading) {
    return (
      <Card>
        <CardContent className="py-8 text-center">
          <p className="text-stone-500 text-sm">Loading model health data...</p>
        </CardContent>
      </Card>
    );
  }

  if (filtered.length === 0) {
    return (
      <Card>
        <CardContent className="py-8 text-center">
          <p className="text-stone-500 text-sm">
            {rows.length === 0
              ? "No model health data yet. Send some chat requests."
              : "No models match your filters."}
          </p>
        </CardContent>
      </Card>
    );
  }

  return (
    <Card>
      <div className="overflow-x-auto">
        <table className="w-full text-sm min-w-[800px]">
          <thead>
            <tr className="border-b border-stone-700 text-stone-500 text-xs">
              <th className="text-left py-2.5 pl-4 pr-2 w-8"></th>
              {COLUMNS.map((col) => (
                <th
                  key={col.key}
                  onClick={() => toggleSort(col.key)}
                  className={`text-${col.align} py-2.5 px-2${col.extra} cursor-pointer select-none hover:text-stone-300 transition-colors`}
                >
                  <span className="inline-flex items-center gap-1">
                    {col.label}
                    {sortKey === col.key && (
                      <svg
                        className="w-3 h-3 text-stone-400"
                        viewBox="0 0 12 12"
                        fill="currentColor"
                      >
                        {sortDir === "asc" ? (
                          <path d="M6 2l4 5H2z" />
                        ) : (
                          <path d="M6 10l4-5H2z" />
                        )}
                      </svg>
                    )}
                  </span>
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {filtered.map((row, i) => {
              const pct = row.success_rate * 100;
              return (
                <tr
                  key={`${row.provider}-${row.model}-${i}`}
                  className="border-b border-stone-800 last:border-0 hover:bg-stone-800/50"
                >
                  {/* Status dot */}
                  <td className="py-2.5 pl-4 pr-2">
                    <span
                      className={`inline-block w-2.5 h-2.5 rounded-full ${statusColor(row.success_rate)}`}
                    />
                  </td>

                  {/* Model name */}
                  <td className="py-2.5 px-2 text-white font-medium truncate max-w-[240px]">
                    {row.model}
                  </td>

                  {/* Provider */}
                  <td className="py-2.5 px-2 text-stone-400 font-mono text-xs">
                    {shortAddress(row.provider)}
                  </td>

                  {/* Total tests */}
                  <td className="py-2.5 px-2 text-right text-stone-400">
                    {row.total_tests.toLocaleString()}
                  </td>

                  {/* Success rate with bar */}
                  <td className="py-2.5 px-2">
                    <div className="flex items-center gap-2">
                      <div className="flex-1 h-1.5 bg-stone-700 rounded-full overflow-hidden">
                        <div
                          className={`h-full rounded-full ${statusColor(row.success_rate)}`}
                          style={{ width: `${Math.min(pct, 100)}%` }}
                        />
                      </div>
                      <span
                        className={`text-xs font-medium w-12 text-right ${rateTextColor(row.success_rate)}`}
                      >
                        {pct.toFixed(0)}%
                      </span>
                    </div>
                  </td>

                  {/* Avg latency */}
                  <td className="py-2.5 px-2 text-right text-stone-400">
                    {row.avg_latency_ms != null
                      ? `${Math.round(row.avg_latency_ms).toLocaleString()}ms`
                      : "-"}
                  </td>

                  {/* First tested */}
                  <td className="py-2.5 px-2 text-right text-stone-500 text-xs">
                    {formatDate(row.first_tested_at)}
                  </td>

                  {/* Last tested */}
                  <td className="py-2.5 pr-4 px-2 text-right text-stone-500 text-xs">
                    {formatDate(row.last_tested_at)}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </Card>
  );
}

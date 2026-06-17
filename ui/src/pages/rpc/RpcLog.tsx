import { useCallback, useEffect, useRef, useState } from "react";
import { Card, CardContent, CardHeader } from "../../components/Card";
import { StyledSelect } from "../../components/StyledSelect";
import { PAGE_SIZES } from "./helpers";
import type { LogPage } from "./types";

// ── RPC Call Log ──────────────────────────────────────────────────────

export function RpcLog() {
  const [page, setPage] = useState<LogPage | null>(null);
  const [offset, setOffset] = useState(0);
  const [limit, setLimit] = useState(50);
  const [filterMethod, setFilterMethod] = useState("");
  const [filterEndpoint, setFilterEndpoint] = useState("");
  const [errorsOnly, setErrorsOnly] = useState(false);
  const [autoRefresh, setAutoRefresh] = useState(true);
  const intervalRef = useRef<number | null>(null);

  const fetchLog = useCallback(async () => {
    const params = new URLSearchParams();
    params.set("offset", String(offset));
    params.set("limit", String(limit));
    if (filterMethod) params.set("method", filterMethod);
    if (filterEndpoint) params.set("endpoint", filterEndpoint);
    if (errorsOnly) params.set("errors_only", "true");
    try {
      const res = await fetch(`/admin/api/rpc/log?${params}`);
      if (res.ok) setPage(await res.json());
    } catch {}
  }, [offset, limit, filterMethod, filterEndpoint, errorsOnly]);

  useEffect(() => {
    fetchLog();
  }, [fetchLog]);

  useEffect(() => {
    if (autoRefresh) {
      intervalRef.current = window.setInterval(fetchLog, 3000);
    }
    return () => {
      if (intervalRef.current) clearInterval(intervalRef.current);
    };
  }, [autoRefresh, fetchLog]);

  const totalPages = page ? Math.ceil(page.total / limit) : 0;
  const currentPage = Math.floor(offset / limit) + 1;

  const shortEndpoint = (url: string) => {
    try {
      return new URL(url).hostname.replace(/^(www\.)/, "");
    } catch {
      return url.slice(0, 30);
    }
  };

  const fmtBytes = (b: number) => {
    if (b === 0) return "-";
    if (b < 1024) return `${b}B`;
    return `${(b / 1024).toFixed(1)}K`;
  };

  const fmtTime = (ts: number) => {
    const d = new Date(ts);
    return d.toLocaleTimeString([], {
      hour12: false,
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
    });
  };

  const Pagination = () =>
    totalPages > 1 ? (
      <div className="flex items-center justify-between py-2">
        <button
          disabled={offset === 0}
          onClick={() => setOffset(Math.max(0, offset - limit))}
          className="px-3 py-1 text-xs text-stone-200 border border-stone-700 rounded disabled:opacity-30 hover:text-white hover:border-stone-500"
        >
          Prev
        </button>
        <span className="text-xs text-stone-300">
          Page {currentPage} of {totalPages}
        </span>
        <button
          disabled={currentPage >= totalPages}
          onClick={() => setOffset(offset + limit)}
          className="px-3 py-1 text-xs text-stone-200 border border-stone-700 rounded disabled:opacity-30 hover:text-white hover:border-stone-500"
        >
          Next
        </button>
      </div>
    ) : null;

  return (
    <Card>
      <CardHeader
        title="RPC call log"
        subtitle="Every Base-chain RPC call since boot. Oldest first."
      />
      <CardContent>
        <div className="flex flex-wrap items-center gap-2 mb-3">
          <input
            type="text"
            value={filterMethod}
            onChange={(e) => {
              setFilterMethod(e.target.value);
              setOffset(0);
            }}
            placeholder="Filter method..."
            className="bg-stone-900 border border-stone-700 rounded px-2 py-1.5 text-xs text-white placeholder-stone-500 font-mono focus:border-green-600 focus:outline-none w-36"
            spellCheck={false}
          />
          <input
            type="text"
            value={filterEndpoint}
            onChange={(e) => {
              setFilterEndpoint(e.target.value);
              setOffset(0);
            }}
            placeholder="Filter endpoint..."
            className="bg-stone-900 border border-stone-700 rounded px-2 py-1.5 text-xs text-white placeholder-stone-500 font-mono focus:border-green-600 focus:outline-none w-40"
            spellCheck={false}
          />
          <label className="flex items-center gap-1.5 text-xs text-stone-300 cursor-pointer select-none">
            <input
              type="checkbox"
              checked={errorsOnly}
              onChange={(e) => {
                setErrorsOnly(e.target.checked);
                setOffset(0);
              }}
              className="accent-red-500"
            />
            Errors only
          </label>
          <StyledSelect
            value={String(limit)}
            onChange={(v) => {
              setLimit(Number(v));
              setOffset(0);
            }}
            options={PAGE_SIZES.map((s) => ({
              value: String(s),
              label: `${s}/page`,
            }))}
          />
          <button
            onClick={() => {
              if (page) {
                navigator.clipboard.writeText(
                  JSON.stringify(page.entries, null, 2),
                );
              }
            }}
            className="px-2 py-1 text-xs text-stone-300 border border-stone-700 rounded hover:text-white hover:border-stone-500"
            title="Copy current page as JSON"
          >
            Copy JSON
          </button>
          <label className="flex items-center gap-1.5 text-xs text-stone-300 cursor-pointer select-none ml-auto">
            <input
              type="checkbox"
              checked={autoRefresh}
              onChange={(e) => setAutoRefresh(e.target.checked)}
              className="accent-green-500"
            />
            Live
          </label>
          {page && (
            <span className="text-[10px] text-stone-400 font-mono">
              {page.total} calls
            </span>
          )}
        </div>

        <Pagination />

        <div className="overflow-x-auto">
          <table className="w-full text-xs font-mono">
            <thead>
              <tr className="text-stone-400 border-b border-stone-800">
                <th className="text-left py-1.5 px-2 font-medium">Time</th>
                <th className="text-left py-1.5 px-2 font-medium">Method</th>
                <th className="text-left py-1.5 px-2 font-medium">Endpoint</th>
                <th className="text-right py-1.5 px-2 font-medium">Latency</th>
                <th className="text-right py-1.5 px-2 font-medium">Req</th>
                <th className="text-right py-1.5 px-2 font-medium">Resp</th>
                <th className="text-center py-1.5 px-2 font-medium">Status</th>
              </tr>
            </thead>
            <tbody>
              {page?.entries.map((entry, i) => (
                <tr
                  key={`${entry.ts}-${i}`}
                  className={`border-b border-stone-800/50 ${entry.ok ? "" : "bg-red-950/20"}`}
                  title={entry.error || undefined}
                >
                  <td className="py-1.5 px-2 text-stone-300 whitespace-nowrap">
                    {fmtTime(entry.ts)}
                  </td>
                  <td className="py-1.5 px-2 text-white whitespace-nowrap">
                    {entry.method}
                  </td>
                  <td className="py-1.5 px-2 text-stone-200 whitespace-nowrap">
                    {shortEndpoint(entry.endpoint)}
                  </td>
                  <td className="py-1.5 px-2 text-right text-stone-200">
                    {entry.latency_ms}ms
                  </td>
                  <td className="py-1.5 px-2 text-right text-stone-400">
                    {fmtBytes(entry.request_bytes)}
                  </td>
                  <td className="py-1.5 px-2 text-right text-stone-200">
                    {fmtBytes(entry.response_bytes)}
                  </td>
                  <td className="py-1.5 px-2 text-center">
                    {entry.ok ? (
                      <span className="text-green-400">OK</span>
                    ) : (
                      <span className="text-red-400" title={entry.error}>
                        ERR
                      </span>
                    )}
                  </td>
                </tr>
              ))}
              {page && page.entries.length === 0 && (
                <tr>
                  <td colSpan={7} className="py-6 text-center text-stone-400">
                    {page.total === 0
                      ? "No RPC calls recorded yet."
                      : "No matching entries."}
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>

        <Pagination />
      </CardContent>
    </Card>
  );
}

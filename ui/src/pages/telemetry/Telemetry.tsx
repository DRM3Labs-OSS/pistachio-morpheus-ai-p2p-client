import { useCallback, useState } from "react";
import { ConfirmModal } from "../../components/ConfirmModal";
import { Dropdown } from "../../components/Dropdown";
import { EventsTable } from "./EventsTable";
import { buildTelemetryJson, buildTelemetryMarkdown } from "./export";
import { SummaryStats } from "./SummaryStats";
import { useTelemetryData } from "./useTelemetryData";

export function Telemetry() {
  const {
    events,
    summary,
    total,
    eventFilter,
    setEventFilter,
    modelFilter,
    setModelFilter,
    sessionFilter,
    setSessionFilter,
    sortKey,
    sortDir,
    toggleSort,
    page,
    setPage,
    pageSize,
    setPageSize,
    loading,
    models,
    sessions,
    sorted,
    clearTelemetry,
  } = useTelemetryData();

  const [copied, setCopied] = useState<"json" | "md" | null>(null);
  const [showClearConfirm, setShowClearConfirm] = useState(false);

  const exportJson = useCallback(() => {
    navigator.clipboard.writeText(buildTelemetryJson(summary, events));
    setCopied("json");
    setTimeout(() => setCopied(null), 2000);
  }, [summary, events]);

  const exportMarkdown = useCallback(() => {
    navigator.clipboard.writeText(buildTelemetryMarkdown(summary, events));
    setCopied("md");
    setTimeout(() => setCopied(null), 2000);
  }, [summary, events]);

  const onClear = useCallback(() => {
    clearTelemetry();
    setShowClearConfirm(false);
  }, [clearTelemetry]);

  if (loading)
    return (
      <div className="flex items-center justify-center h-64 text-stone-500">
        Loading telemetry...
      </div>
    );

  const s = summary;

  return (
    <div className="space-y-4 max-w-7xl mx-auto pb-12">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-bold text-white">Telemetry</h1>
          <p className="text-sm text-stone-400 mt-0.5">
            Every inference persisted. Click a row for full detail.
          </p>
        </div>
        <div className="flex gap-2">
          <button
            onClick={exportJson}
            className="px-3 py-1.5 text-xs font-mono border border-stone-600 text-stone-400 hover:text-stone-200 hover:border-stone-500 transition-colors"
          >
            {copied === "json" ? "Copied!" : "Copy JSON"}
          </button>
          <button
            onClick={exportMarkdown}
            className="px-3 py-1.5 text-xs font-mono border border-stone-600 text-stone-400 hover:text-stone-200 hover:border-stone-500 transition-colors"
          >
            {copied === "md" ? "Copied!" : "Copy MD"}
          </button>
          <button
            onClick={() => setShowClearConfirm(true)}
            className="px-3 py-1.5 text-xs font-mono border border-red-800/50 text-red-400/70 hover:text-red-300 hover:border-red-700 transition-colors"
          >
            Clear
          </button>
        </div>
      </div>

      <ConfirmModal
        open={showClearConfirm}
        title="Clear Telemetry"
        message="Clear all telemetry data? This cannot be undone."
        confirmLabel="Clear All"
        cancelLabel="Cancel"
        danger
        onConfirm={onClear}
        onCancel={() => setShowClearConfirm(false)}
      />

      {/* Summary Stats */}
      {s && <SummaryStats s={s} />}

      {/* Filters */}
      <div className="flex flex-wrap items-center gap-2">
        {(["all", "inference", "session.open", "session.close"] as const).map(
          (f) => (
            <button
              key={f}
              onClick={() => setEventFilter(f)}
              className={`px-2.5 py-1 text-[11px] font-mono border transition-colors ${eventFilter === f ? "border-green-600/50 text-green-400 bg-green-900/20" : "border-stone-700 text-stone-500 hover:text-stone-300"}`}
            >
              {f === "all" ? "ALL" : f.toUpperCase()}
            </button>
          ),
        )}
        <span className="text-stone-700">|</span>
        <Dropdown
          value={modelFilter}
          onChange={setModelFilter}
          placeholder="All Models"
          options={[
            { value: "all", label: "All Models" },
            ...models.map((m) => ({ value: m, label: m })),
          ]}
        />
        <Dropdown
          value={sessionFilter}
          onChange={setSessionFilter}
          placeholder="All Sessions"
          options={[
            { value: "", label: "All Sessions" },
            ...sessions.map((sess) => ({
              value: sess,
              label: `${sess.slice(0, 14)}...`,
            })),
          ]}
        />
        <span className="text-xs text-stone-600 ml-auto">
          {total} event{total !== 1 ? "s" : ""}
        </span>
      </div>

      {/* Events Table */}
      <EventsTable
        sorted={sorted}
        total={total}
        sortKey={sortKey}
        sortDir={sortDir}
        toggleSort={toggleSort}
        setModelFilter={setModelFilter}
        setSessionFilter={setSessionFilter}
      />

      {/* Pagination */}
      {total > 0 && (
        <div className="flex items-center justify-between text-xs text-stone-400">
          <div className="flex items-center gap-2">
            <span>Rows per page:</span>
            {[100, 250, 500, 1000].map((sz) => (
              <button
                key={sz}
                onClick={() => {
                  setPageSize(sz);
                  setPage(0);
                }}
                className={`px-2 py-0.5 font-mono border transition-colors ${pageSize === sz ? "border-green-600/50 text-green-400 bg-green-900/20" : "border-stone-700 text-stone-500 hover:text-stone-300"}`}
              >
                {sz}
              </button>
            ))}
          </div>
          <div className="flex items-center gap-3">
            <span className="text-stone-500">
              {page * pageSize + 1}–{Math.min((page + 1) * pageSize, total)} of{" "}
              {total.toLocaleString()}
            </span>
            <button
              onClick={() => setPage(Math.max(0, page - 1))}
              disabled={page === 0}
              className={`px-2 py-0.5 border border-stone-700 ${page === 0 ? "text-stone-700" : "text-stone-400 hover:text-white hover:border-stone-500"}`}
            >
              ← Prev
            </button>
            <button
              onClick={() => setPage(page + 1)}
              disabled={(page + 1) * pageSize >= total}
              className={`px-2 py-0.5 border border-stone-700 ${(page + 1) * pageSize >= total ? "text-stone-700" : "text-stone-400 hover:text-white hover:border-stone-500"}`}
            >
              Next →
            </button>
          </div>
        </div>
      )}
    </div>
  );
}

import { useCallback, useEffect, useMemo, useState } from "react";
import { fetchApi } from "../../api/client";
import type {
  SortDir,
  SortKey,
  TelemetryEvent,
  TelemetrySummary,
} from "./types";

export function useTelemetryData() {
  const [events, setEvents] = useState<TelemetryEvent[]>([]);
  const [summary, setSummary] = useState<TelemetrySummary | null>(null);
  const [total, setTotal] = useState(0);
  const [eventFilter, setEventFilter] = useState<string>("all");
  const [modelFilter, setModelFilter] = useState<string>("all");
  const [sessionFilter, setSessionFilter] = useState<string>("");
  const [sortKey, setSortKey] = useState<SortKey>("ts");
  const [sortDir, setSortDir] = useState<SortDir>("desc");
  const [page, setPage] = useState(0);
  const [pageSize, setPageSize] = useState(500);
  const [loading, setLoading] = useState(true);

  const fetchData = useCallback(async () => {
    let params = `limit=${pageSize}&offset=${page * pageSize}`;
    if (eventFilter !== "all") params += `&event=${eventFilter}`;
    if (modelFilter !== "all")
      params += `&model=${encodeURIComponent(modelFilter)}`;
    if (sessionFilter) params += `&session=${encodeURIComponent(sessionFilter)}`;
    const [evtRes, sumRes] = await Promise.all([
      fetchApi<{ events: TelemetryEvent[]; total: number }>(
        `/api/telemetry?${params}`,
      ),
      fetchApi<TelemetrySummary>("/api/telemetry/summary"),
    ]);
    if (evtRes.ok && evtRes.data) {
      setEvents(evtRes.data.events || []);
      setTotal(evtRes.data.total);
    }
    if (sumRes.ok && sumRes.data) setSummary(sumRes.data);
    setLoading(false);
  }, [eventFilter, modelFilter, sessionFilter, page, pageSize]);

  useEffect(() => {
    fetchData();
    const i = setInterval(fetchData, 5000);
    return () => clearInterval(i);
  }, [fetchData]);

  const models = useMemo(() => {
    const set = new Set<string>();
    events.forEach((e) => {
      if (e.model) set.add(e.model);
    });
    return Array.from(set).sort();
  }, [events]);

  const sessions = useMemo(() => {
    const set = new Set<string>();
    events.forEach((e) => {
      if (e.session_id) set.add(e.session_id);
    });
    return Array.from(set).sort();
  }, [events]);

  const sorted = useMemo(() => {
    const arr = [...events];
    arr.sort((a, b) => {
      let av: number | string = 0,
        bv: number | string = 0;
      switch (sortKey) {
        case "ts":
          av = a.ts;
          bv = b.ts;
          break;
        case "total_ms":
          av = a.total_ms ?? 0;
          bv = b.total_ms ?? 0;
          break;
        case "provider_ms":
          av = a.provider_ms ?? 0;
          bv = b.provider_ms ?? 0;
          break;
        case "prompt_tokens":
          av = a.prompt_tokens ?? 0;
          bv = b.prompt_tokens ?? 0;
          break;
        case "completion_tokens":
          av = a.completion_tokens ?? 0;
          bv = b.completion_tokens ?? 0;
          break;
        case "finish_reason":
          av = a.finish_reason ?? "";
          bv = b.finish_reason ?? "";
          break;
        case "ok":
          av = a.ok ? 1 : 0;
          bv = b.ok ? 1 : 0;
          break;
      }
      if (av < bv) return sortDir === "asc" ? -1 : 1;
      if (av > bv) return sortDir === "asc" ? 1 : -1;
      return 0;
    });
    return arr;
  }, [events, sortKey, sortDir]);

  const toggleSort = useCallback(
    (key: SortKey) => {
      if (sortKey === key) setSortDir(sortDir === "asc" ? "desc" : "asc");
      else {
        setSortKey(key);
        setSortDir("desc");
      }
    },
    [sortKey, sortDir],
  );

  const clearTelemetry = useCallback(async () => {
    await fetchApi("/api/telemetry", { method: "DELETE" });
    fetchData();
  }, [fetchData]);

  return {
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
    fetchData,
    clearTelemetry,
  };
}

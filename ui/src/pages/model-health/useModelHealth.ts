import { useState, useEffect, useMemo, useCallback } from "react";
import { fetchApi } from "../../api/client";
import type { HistogramRow, DbStats, SourceFilter, SortKey } from "./types";

export function useModelHealth() {
  const [rows, setRows] = useState<HistogramRow[]>([]);
  const [stats, setStats] = useState<DbStats | null>(null);
  const [loading, setLoading] = useState(true);

  // Filters
  const [providerFilter, setProviderFilter] = useState("all");
  const [searchText, setSearchText] = useState("");
  const [sourceFilter, setSourceFilter] = useState<SourceFilter>("all");
  const [showExcluded, setShowExcluded] = useState(false);
  const [excludedModels, setExcludedModels] = useState<Set<string>>(new Set());
  const [sortKey, setSortKey] = useState<SortKey>("last_tested");
  const [sortDir, setSortDir] = useState<"asc" | "desc">("desc");

  const toggleSort = (key: SortKey) => {
    if (sortKey === key) setSortDir((d) => (d === "asc" ? "desc" : "asc"));
    else {
      setSortKey(key);
      setSortDir(key === "model" || key === "provider" ? "asc" : "desc");
    }
  };

  // Provider address → endpoint map (from marketplace)
  const [providerEndpoints, setProviderEndpoints] = useState<
    Record<string, string>
  >({});

  // Fetch data
  const loadData = useCallback(async () => {
    setLoading(true);
    const [histRes, statsRes, mktRes] = await Promise.all([
      fetchApi<{ models: HistogramRow[]; total: number }>(
        "/api/model-health/histogram",
      ),
      fetchApi<DbStats>("/api/model-health/stats"),
      fetchApi<{ providers: Array<{ address: string; endpoint: string }> }>(
        "/api/marketplace",
      ),
    ]);
    if (histRes.ok && histRes.data?.models) setRows(histRes.data.models);
    if (statsRes.ok && statsRes.data) setStats(statsRes.data);
    if (mktRes.ok && mktRes.data?.providers) {
      const map: Record<string, string> = {};
      for (const p of mktRes.data.providers)
        map[p.address.toLowerCase()] = p.endpoint;
      setProviderEndpoints(map);
    }
    fetchApi<Record<string, string>>("/api/preferences").then((r) => {
      if (r.ok && r.data?.excluded_models) {
        try {
          setExcludedModels(new Set(JSON.parse(r.data.excluded_models)));
        } catch {}
      }
    });
    setLoading(false);
  }, []);

  useEffect(() => {
    loadData();
  }, [loadData]);

  // Actions
  const handleFlush = async () => {
    await fetchApi("/api/model-health/flush", { method: "POST" });
    await loadData();
  };

  const handleClear = async () => {
    await fetchApi("/api/model-health", { method: "DELETE" });
    setRows([]);
    setStats(null);
  };

  // Unique providers for dropdown
  const providers = useMemo(() => {
    const set = new Set(rows.map((r) => r.provider));
    return Array.from(set).sort();
  }, [rows]);

  // Filter + sort
  const filtered = useMemo(() => {
    let result = [...rows];

    if (!showExcluded && excludedModels.size > 0) {
      result = result.filter((r) => !excludedModels.has(r.model));
    }

    if (providerFilter !== "all") {
      result = result.filter((r) => r.provider === providerFilter);
    }

    if (searchText.trim()) {
      const q = searchText.trim().toLowerCase();
      result = result.filter((r) => r.model.toLowerCase().includes(q));
    }

    // Source filter: model names often contain hints about their source.
    // This is a best-effort heuristic based on naming conventions.
    if (sourceFilter !== "all") {
      // Placeholder: server-side source tagging would be more reliable.
      // For now, all rows pass through since the histogram does not carry a source field.
    }

    result.sort((a, b) => {
      let cmp = 0;
      switch (sortKey) {
        case "model":
          cmp = a.model.localeCompare(b.model);
          break;
        case "provider":
          cmp = a.provider.localeCompare(b.provider);
          break;
        case "total_tests":
          cmp = a.total_tests - b.total_tests;
          break;
        case "success_rate":
          cmp = a.success_rate - b.success_rate;
          break;
        case "avg_latency":
          cmp = (a.avg_latency_ms ?? Infinity) - (b.avg_latency_ms ?? Infinity);
          break;
        case "first_tested":
          cmp = (a.first_tested_at || "").localeCompare(
            b.first_tested_at || "",
          );
          break;
        case "last_tested":
          cmp = (a.last_tested_at || "").localeCompare(b.last_tested_at || "");
          break;
      }
      return sortDir === "asc" ? cmp : -cmp;
    });

    return result;
  }, [
    rows,
    providerFilter,
    searchText,
    sourceFilter,
    sortKey,
    sortDir,
    showExcluded,
    excludedModels,
  ]);

  // Aggregate stats
  const totalModels = rows.length;
  const overallSuccessRate =
    rows.length > 0
      ? rows.reduce((sum, r) => sum + r.total_alive, 0) /
        rows.reduce((sum, r) => sum + r.total_tests, 0)
      : 0;
  const avgLatency = (() => {
    const withLatency = rows.filter((r) => r.avg_latency_ms != null);
    if (withLatency.length === 0) return 0;
    return (
      withLatency.reduce((sum, r) => sum + (r.avg_latency_ms || 0), 0) /
      withLatency.length
    );
  })();
  const totalInferences = rows.reduce((sum, r) => sum + r.total_tests, 0);

  return {
    rows,
    stats,
    loading,
    providers,
    filtered,
    providerEndpoints,
    // filter state
    providerFilter,
    setProviderFilter,
    searchText,
    setSearchText,
    sourceFilter,
    setSourceFilter,
    showExcluded,
    setShowExcluded,
    excludedModels,
    sortKey,
    setSortKey,
    sortDir,
    setSortDir,
    toggleSort,
    // actions
    handleFlush,
    handleClear,
    // aggregates
    totalModels,
    overallSuccessRate,
    avgLatency,
    totalInferences,
  };
}

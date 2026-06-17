import { useState, useEffect } from "react";
import { fetchApi } from "../../api/client";
import type {
  MarketplaceData,
  HealthSummary,
  ModelInfo,
  SortKey,
  SortDir,
} from "./blacklist-types";

// All data-loading, mutation, sorting, and derived state for the Blacklist.
export function useBlacklist() {
  const [marketplace, setMarketplace] = useState<MarketplaceData | null>(null);
  const [selectedProvider, setSelectedProvider] = useState<string>("");
  const [excluded, setExcluded] = useState<Set<string>>(new Set());
  const [health, setHealth] = useState<Map<string, HealthSummary>>(new Map());
  const [sessionCounts, setSessionCounts] = useState<Map<string, number>>(
    new Map(),
  );
  const [saving, setSaving] = useState(false);
  const [toast, setToast] = useState<{ msg: string; ok: boolean } | null>(null);
  const [sort, setSort] = useState<{ key: SortKey; dir: SortDir }>({
    key: "model",
    dir: "asc",
  });

  useEffect(() => {
    fetchApi<MarketplaceData>("/api/marketplace").then((r) => {
      if (r.ok && r.data) {
        setMarketplace(r.data);
        if (r.data.providers.length > 0) {
          const best = r.data.providers.reduce((a, b) =>
            a.bids.length > b.bids.length ? a : b,
          );
          setSelectedProvider(best.address);
        }
      }
    });

    // All-source model health (chat + any future sources).
    fetchApi<{ models: HealthSummary[] }>("/api/model-health").then((r) => {
      if (r.ok && r.data?.models) {
        const m = new Map<string, HealthSummary>();
        for (const h of r.data.models) m.set(h.model.toLowerCase(), h);
        setHealth(m);
      }
    });

    fetchApi<{ data: ModelInfo[] }>("/api/models").then((r) => {
      if (r.ok && r.data?.data) {
        const m = new Map<string, number>();
        for (const model of r.data.data)
          m.set(model.id.toLowerCase(), model.lanes || 0);
        setSessionCounts(m);
      }
    });

    fetchApi<Record<string, string>>("/api/preferences").then((r) => {
      if (r.ok && r.data?.excluded_models) {
        try {
          setExcluded(new Set(JSON.parse(r.data.excluded_models)));
        } catch {}
      }
    });
  }, []);

  const provider = marketplace?.providers.find(
    (p) => p.address === selectedProvider,
  );
  const bids = (provider?.bids || []).filter(
    (b) => !b.model.toLowerCase().includes("embedding"),
  );

  const save = async (next: Set<string>) => {
    setExcluded(next);
    setSaving(true);
    const res = await fetchApi<{ ok?: boolean; error?: string }>(
      "/api/preferences",
      {
        method: "PUT",
        body: JSON.stringify({ excluded_models: JSON.stringify([...next]) }),
      },
    );
    setSaving(false);
    if (res.ok && res.data?.ok !== false) {
      setToast({
        msg: `${next.size} model${next.size === 1 ? "" : "s"} excluded`,
        ok: true,
      });
    } else {
      setToast({
        msg: `Save failed: ${res.data?.error || res.error || "unknown"}`,
        ok: false,
      });
    }
    setTimeout(() => setToast(null), 3000);
  };

  const toggle = (id: string) => {
    const next = new Set(excluded);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    save(next);
  };

  const toggleSort = (key: SortKey) => {
    setSort((prev) =>
      prev.key === key
        ? { key, dir: prev.dir === "asc" ? "desc" : "asc" }
        : { key, dir: "asc" },
    );
  };

  const getRate = (map: Map<string, HealthSummary>, model: string) =>
    map.get(model.toLowerCase())?.success_rate ?? -1;

  const sorted = [...bids].sort((a, b) => {
    const ae = excluded.has(a.model) ? 1 : 0;
    const be = excluded.has(b.model) ? 1 : 0;
    if (ae !== be) return ae - be;
    const dir = sort.dir === "asc" ? 1 : -1;
    if (sort.key === "model") return a.model.localeCompare(b.model) * dir;
    if (sort.key === "sessions")
      return (
        ((sessionCounts.get(a.model.toLowerCase()) || 0) -
          (sessionCounts.get(b.model.toLowerCase()) || 0)) *
        dir
      );
    if (sort.key === "health")
      return (getRate(health, a.model) - getRate(health, b.model)) * dir;
    return 0;
  });

  const sortedProviders = [...(marketplace?.providers || [])]
    .sort((a, b) => b.bids.length - a.bids.length)
    .filter((p) => p.bids.length > 0);
  const excludedCount = bids.filter((b) => excluded.has(b.model)).length;
  const arrow = (key: SortKey) =>
    sort.key === key ? (sort.dir === "asc" ? " ▲" : " ▼") : "";

  return {
    selectedProvider,
    setSelectedProvider,
    excluded,
    health,
    sessionCounts,
    saving,
    toast,
    provider,
    bids,
    save,
    toggle,
    toggleSort,
    sorted,
    sortedProviders,
    excludedCount,
    arrow,
  };
}

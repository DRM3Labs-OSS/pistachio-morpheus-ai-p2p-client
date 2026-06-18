import { useCallback, useEffect, useState } from "react";
import { capabilityEquals } from "./helpers";
import type {
  RpcCapability,
  EndpointView,
  GetResponse,
  TestResponse,
} from "./types";

// All RPC-config state, fetching, and mutation handlers for the Rpc page.
export function useRpcConfig() {
  const [endpoints, setEndpoints] = useState<EndpointView[]>([]);
  const [source, setSource] = useState<GetResponse["source"]>("default");
  const [envSource, setEnvSource] = useState<GetResponse["env_source"]>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [hidden, setHidden] = useState(false);
  const [hiddenMessage, setHiddenMessage] = useState<string | null>(null);

  // New-endpoint form
  const [newUrl, setNewUrl] = useState("");
  const [newLabel, setNewLabel] = useState("");
  const [newCaps, setNewCaps] = useState<RpcCapability[]>([]);
  const [newMaxRps, setNewMaxRps] = useState("");

  // Per-endpoint test result, keyed by URL.
  const [testResults, setTestResults] = useState<
    Record<string, TestResponse | "loading">
  >({});
  const [testingAll, setTestingAll] = useState(false);

  const fetchConfig = useCallback(async () => {
    try {
      const res = await fetch("/admin/api/rpc");
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const ctype = res.headers.get("content-type") || "";
      if (!ctype.includes("application/json")) {
        // Gateway/setup-mode routers don't register /admin/api/rpc; the
        // request falls through to the SPA HTML. Surface that as a clean
        // state, not a JSON parse error.
        setError(
          "RPC configuration is only available on local installs. This instance is running in gateway or setup mode.",
        );
        setEndpoints([]);
        return;
      }
      const data: GetResponse = await res.json();
      setEndpoints(data.endpoints);
      setSource(data.source);
      setEnvSource(data.env_source ?? null);
      setHidden(!!data.hidden);
      setHiddenMessage(data.hidden_message ?? null);
      setError(null);
    } catch (e: unknown) {
      setError(`Failed to load RPC config: ${(e as Error).message}`);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    fetchConfig();
  }, [fetchConfig]);

  const save = useCallback(
    async (next: EndpointView[]) => {
      setSaving(true);
      setError(null);
      setNotice(null);
      try {
        const body = {
          endpoints: next.map((ep, i) => ({
            url: ep.url,
            label: ep.label ?? null,
            priority: i,
            capabilities: ep.capabilities,
            max_rps: ep.max_rps ?? null,
          })),
        };
        const res = await fetch("/admin/api/rpc", {
          method: "PUT",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(body),
        });
        if (!res.ok) {
          const err = await res.json().catch(() => ({}));
          throw new Error(err.error || `HTTP ${res.status}`);
        }
        setNotice(
          "RPC config saved. Restart Pistachio for the new list to take effect.",
        );
        await fetchConfig();
      } catch (e: unknown) {
        setError(`Save failed: ${(e as Error).message}`);
      } finally {
        setSaving(false);
      }
    },
    [fetchConfig],
  );

  const handleAdd = useCallback(() => {
    const url = newUrl.trim();
    if (!url) {
      setError("URL required.");
      return;
    }
    if (endpoints.some((e) => e.url === url)) {
      setError("That endpoint is already in the list.");
      return;
    }
    const next = [
      ...endpoints,
      {
        url,
        label: newLabel.trim() || null,
        priority: endpoints.length,
        capabilities: newCaps,
        max_rps: newMaxRps.trim() ? Number(newMaxRps.trim()) : null,
      },
    ];
    setNewUrl("");
    setNewLabel("");
    setNewCaps([]);
    setNewMaxRps("");
    save(next);
  }, [endpoints, newUrl, newLabel, newCaps, newMaxRps, save]);

  const handleDelete = useCallback(
    (url: string) => {
      const next = endpoints.filter((e) => e.url !== url);
      save(next);
    },
    [endpoints, save],
  );

  const handleMove = useCallback(
    (index: number, direction: -1 | 1) => {
      const target = index + direction;
      if (target < 0 || target >= endpoints.length) return;
      const next = [...endpoints];
      const [moved] = next.splice(index, 1);
      next.splice(target, 0, moved);
      save(next);
    },
    [endpoints, save],
  );

  const handleResetToDefaults = useCallback(async () => {
    save([]);
  }, [save]);

  const handleTest = useCallback(async (url: string) => {
    setTestResults((prev) => ({ ...prev, [url]: "loading" }));
    try {
      const res = await fetch("/admin/api/rpc/test", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ url }),
      });
      const data: TestResponse = await res.json();
      setTestResults((prev) => ({ ...prev, [url]: data }));
    } catch (e: unknown) {
      setTestResults((prev) => ({
        ...prev,
        [url]: {
          ok: false,
          latency_ms: 0,
          error: (e as Error).message,
        } as TestResponse,
      }));
    }
  }, []);

  const handleTestAll = useCallback(async () => {
    if (endpoints.length === 0) return;
    setTestingAll(true);
    const loading: Record<string, "loading"> = {};
    for (const ep of endpoints) loading[ep.url] = "loading";
    setTestResults(loading);
    await Promise.all(endpoints.map((ep) => handleTest(ep.url)));
    setTestingAll(false);
  }, [endpoints, handleTest]);

  const toggleCap = (cap: RpcCapability) => {
    setNewCaps((prev) =>
      prev.some((c) => capabilityEquals(c, cap))
        ? prev.filter((c) => !capabilityEquals(c, cap))
        : [...prev, cap],
    );
  };

  return {
    endpoints,
    source,
    envSource,
    loading,
    saving,
    error,
    notice,
    hidden,
    hiddenMessage,
    newUrl,
    setNewUrl,
    newLabel,
    setNewLabel,
    newCaps,
    newMaxRps,
    setNewMaxRps,
    testResults,
    testingAll,
    handleAdd,
    handleDelete,
    handleMove,
    handleResetToDefaults,
    handleTest,
    handleTestAll,
    toggleCap,
  };
}

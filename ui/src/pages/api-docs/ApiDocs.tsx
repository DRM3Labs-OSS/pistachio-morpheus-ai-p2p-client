/**
 * API Playground Page
 *
 * Three-level navigation:
 * 1. Top: Inference API / Admin API (primary tabs in header area)
 * 2. Under Inference: OpenAI/Anthropic pill toggle (format switcher)
 * 3. Category tabs: Inference/Data/Health or Sessions/Wallet/Keys
 */

import { useState, useEffect } from "react";
import { Link } from "react-router-dom";
import { ApiPlayground } from "../../components/ApiPlayground";
import { QuickConnectCard } from "../../components/QuickConnectCard";
import { ThemedDropdown } from "../../components/ThemedDropdown";
import { useDataStore } from "../../stores/dataStore";
import { PageHeader } from "../../components/PageHeader";
import { ApiIcon } from "../../components/nav/icons";

type ApiFormat = "openai" | "anthropic";

export function ApiDocs() {
  const [pageTab, setPageTab] = useState<"inference" | "admin" | "endpoints">(
    "inference",
  );
  const [apiFormat, setApiFormat] = useState<ApiFormat>("openai");
  const models = useDataStore((s) => s.models);

  const [keys, setKeys] = useState<any[]>([]);
  const [selectedKey, setSelectedKey] = useState("");
  useEffect(() => {
    fetch("/admin/api/keys")
      .then((r) => r.json())
      .then((data) => {
        const active = (data.keys || []).filter((k: any) => !k.revoked_at);
        setKeys(active);
        if (active.length > 0 && !selectedKey) setSelectedKey(active[0].key);
      })
      .catch(() => {});
  }, []);

  const stakedModels = models.filter((m) => (m.lanes || 0) > 0);
  const defaultModel =
    stakedModels.length > 0 ? stakedModels[0].id : "llama-3.3-70b";
  const [selectedModel, setSelectedModel] = useState("");
  useEffect(() => {
    if (!selectedModel && stakedModels.length > 0)
      setSelectedModel(stakedModels[0].id);
  }, [models]);
  const model = selectedModel || defaultModel;

  const sdkStatus = useDataStore((s) => s.sdkStatus);
  const isGateway = sdkStatus?.isGateway ?? false;
  const apiKey = selectedKey || "your-api-key";

  return (
    <div className="space-y-5 overflow-hidden">
      {/* Header with primary API tabs */}
      <PageHeader icon={<ApiIcon />} title="API Playground">
        <div className="flex gap-1">
          <button
            onClick={() => setPageTab("inference")}
            className={`px-4 py-1.5 text-xs font-semibold uppercase tracking-wider border transition-colors ${
              pageTab === "inference"
                ? "border-green-500/50 bg-green-500/10 text-green-400"
                : "border-stone-700 text-stone-400 hover:text-stone-300"
            }`}
          >
            Inference
          </button>
          <button
            onClick={() => setPageTab("admin")}
            className={`px-4 py-1.5 text-xs font-semibold uppercase tracking-wider border transition-colors ${
              pageTab === "admin"
                ? "border-blue-500/50 bg-blue-500/10 text-blue-400"
                : "border-stone-700 text-stone-400 hover:text-stone-300"
            }`}
          >
            Admin
          </button>
          <button
            onClick={() => setPageTab("endpoints")}
            className={`px-4 py-1.5 text-xs font-semibold uppercase tracking-wider border transition-colors ${
              pageTab === "endpoints"
                ? "border-amber-500/50 bg-amber-500/10 text-amber-400"
                : "border-stone-700 text-stone-400 hover:text-stone-300"
            }`}
          >
            Endpoints
          </button>
        </div>
      </PageHeader>

      {/* One-click Connect Claude Code / Cursor / SDKs */}
      {pageTab === "inference" && (
        <QuickConnectCard apiKey={selectedKey || undefined} />
      )}

      {/* Endpoints reference tab */}
      {pageTab === "endpoints" && (
        <ApiPlayground
          apiKey={apiKey}
          isGateway={isGateway}
          apiFormat={apiFormat}
          model={model}
          showEndpointsOnly
        />
      )}

      {/* Format toggle: only visible under Inference */}
      {pageTab === "inference" && (
        <div className="flex items-center gap-2">
          <div className="inline-flex bg-stone-800/80 border border-stone-700/50 rounded p-0.5">
            <button
              onClick={() => setApiFormat("openai")}
              className={`px-3 py-1 text-[10px] font-bold uppercase tracking-wider rounded transition-all ${
                apiFormat === "openai"
                  ? "bg-green-500/15 text-green-400 shadow-sm"
                  : "text-stone-400 hover:text-stone-300"
              }`}
            >
              OpenAI
            </button>
            <button
              onClick={() => setApiFormat("anthropic")}
              className={`px-3 py-1 text-[10px] font-bold uppercase tracking-wider rounded transition-all ${
                apiFormat === "anthropic"
                  ? "bg-purple-500/15 text-purple-400 shadow-sm"
                  : "text-stone-400 hover:text-stone-300"
              }`}
            >
              Anthropic
            </button>
          </div>
          <code className="text-[11px] text-stone-300 font-mono">
            {apiFormat === "openai" ? "/v1/chat/completions" : "/v1/messages"}
          </code>
        </div>
      )}

      {/* Playground (inference/admin only) */}
      {(pageTab === "inference" || pageTab === "admin") && (
        <ApiPlayground
          apiKey={apiKey}
          isGateway={isGateway}
          apiFormat={apiFormat}
          model={model}
          categories={
            pageTab === "inference"
              ? ["Inference", "Data", "Health"]
              : ["Sessions", "Wallet", "Keys"]
          }
        />
      )}

      {/* Key + Model selectors (inference/admin only) */}
      {(pageTab === "inference" || pageTab === "admin") && (
        <div className="bg-stone-900 border border-stone-700/50 p-4">
          <div className="flex flex-wrap gap-4 items-start">
            <div className="flex-1 min-w-[200px]">
              <div className="text-[10px] uppercase tracking-wider text-stone-400 font-semibold mb-2">
                API Key
              </div>
              {keys.length > 0 ? (
                <>
                  <ThemedDropdown
                    value={selectedKey}
                    onChange={setSelectedKey}
                    options={keys.map((k: any) => ({
                      value: k.key,
                      label: `${k.name}: ${k.key.slice(0, 12)}...`,
                    }))}
                    placeholder="Select API key"
                  />
                  {selectedKey && (
                    <button
                      onClick={() => navigator.clipboard.writeText(selectedKey)}
                      className="text-[10px] text-stone-400 hover:text-green-400 mt-1 transition-colors"
                    >
                      Copy full key
                    </button>
                  )}
                </>
              ) : (
                <Link
                  to="/admin/api-keys"
                  className="block bg-stone-800 border border-stone-700 border-dashed px-3 py-2 text-xs text-stone-400 hover:text-green-400 hover:border-green-600 transition-colors"
                >
                  + Create your first API key
                </Link>
              )}
            </div>
            <div className="flex-1 min-w-[200px]">
              <div className="text-[10px] uppercase tracking-wider text-stone-400 font-semibold mb-2">
                Model
              </div>
              <ThemedDropdown
                value={model}
                onChange={setSelectedModel}
                options={[
                  ...(stakedModels.length > 0
                    ? stakedModels.map((m) => ({
                        value: m.id,
                        label: `${m.displayName || m.id} (${m.lanes || 0} lanes)`,
                        group: "Staked",
                      }))
                    : models.slice(0, 10).map((m) => ({
                        value: m.id,
                        label: m.displayName || m.id,
                        group: "Available",
                      }))),
                ]}
                placeholder="Select model"
              />
              {stakedModels.length === 0 && models.length > 0 && (
                <div className="text-[10px] text-amber-500 mt-1">
                  No staked models. Stake first to use inference.
                </div>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

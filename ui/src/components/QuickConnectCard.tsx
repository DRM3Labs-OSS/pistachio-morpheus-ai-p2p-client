import { useState } from "react";
import { useDataStore } from "../stores/dataStore";
import { API_BASE } from "../api/client/base";

type ToolTab = "claude-code" | "cursor" | "openai" | "anthropic";

export function QuickConnectCard({ apiKey }: { apiKey?: string }) {
  const [tab, setTab] = useState<ToolTab>("claude-code");
  const [copied, setCopied] = useState(false);
  const [probe, setProbe] = useState<{
    status: "idle" | "running" | "ok" | "err";
    detail: string;
  }>({ status: "idle", detail: "" });

  const models = useDataStore((s) => s.models);
  const sdkStatus = useDataStore((s) => s.sdkStatus);
  const stakedModels = models.filter((m) => (m.lanes || 0) > 0);
  const modelId =
    stakedModels[0]?.id || models[0]?.id || "deepseek-v4-flash";

  const origin =
    typeof window !== "undefined" && window.location.origin.startsWith("http")
      ? window.location.origin
      : "http://127.0.0.1:19377";
  const openaiBase = `${origin}/inference/v1`;
  const anthropicBase = `${origin}/inference`;
  const keyValue =
    apiKey ||
    (sdkStatus?.isGateway ? "pst_your_api_key" : "pistachio-local");

  const snippets: Record<ToolTab, { label: string; hint: string; code: string }> = {
    "claude-code": {
      label: "Claude Code",
      hint: "Run Claude Code directly against your local/VPC Morpheus staked lanes (Anthropic SSE):",
      code: `ANTHROPIC_BASE_URL="${anthropicBase}" \\
ANTHROPIC_API_KEY="${keyValue}" \\
claude --model "${modelId}"`,
    },
    cursor: {
      label: "Cursor",
      hint: "Cursor Settings → Models → OpenAI API Key → Override OpenAI Base URL:",
      code: `Base URL: ${openaiBase}
API Key:  ${keyValue}
Model:    ${modelId}`,
    },
    openai: {
      label: "OpenAI SDK",
      hint: "Drop-in OpenAI SDK (TypeScript / Python):",
      code: `import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "${openaiBase}",
  apiKey: "${keyValue}",
});

const res = await client.chat.completions.create({
  model: "${modelId}",
  messages: [{ role: "user", content: "Hello from Morpheus P2P!" }],
  stream: true,
});`,
    },
    anthropic: {
      label: "Anthropic SDK",
      hint: "Drop-in Anthropic Messages API (TypeScript / Python):",
      code: `import Anthropic from "@anthropic-ai/sdk";

const client = new Anthropic({
  baseURL: "${anthropicBase}",
  apiKey: "${keyValue}",
});

const msg = await client.messages.create({
  model: "${modelId}",
  max_tokens: 1024,
  messages: [{ role: "user", content: "Hello from Morpheus P2P!" }],
});`,
    },
  };

  const active = snippets[tab];

  const handleCopy = () => {
    navigator.clipboard.writeText(active.code).catch(() => {});
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  };

  const handleTest = async () => {
    setProbe({ status: "running", detail: "Testing gateway..." });
    const t0 = performance.now();
    try {
      const headers: Record<string, string> = {};
      if (apiKey) headers["Authorization"] = `Bearer ${apiKey}`;
      const [hRes, mRes] = await Promise.all([
        fetch(`${API_BASE}/inference/health`),
        fetch(`${API_BASE}/inference/v1/models`, { headers }),
      ]);
      const ms = Math.round(performance.now() - t0);
      if (hRes.ok) {
        let modelCount = stakedModels.length;
        if (mRes.ok) {
          const mJson = await mRes.json();
          if (Array.isArray(mJson?.data)) modelCount = mJson.data.length;
        }
        setProbe({
          status: "ok",
          detail: `Gateway healthy (${ms}ms) · ${modelCount} model(s) exposed`,
        });
      } else {
        setProbe({
          status: "err",
          detail: `Gateway returned HTTP ${hRes.status}`,
        });
      }
    } catch {
      setProbe({
        status: "err",
        detail: "Could not reach gateway health endpoint",
      });
    }
  };

  return (
    <div className="bg-stone-900 border border-stone-700/70 rounded-lg p-4 space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h2 className="text-sm font-semibold text-white">
            Quick Connect — Claude Code, Cursor &amp; SDKs
          </h2>
          <p className="text-xs text-stone-400">
            Point any OpenAI or Anthropic tool straight at this Pistachio
            gateway.
          </p>
        </div>
        <button
          type="button"
          onClick={handleTest}
          disabled={probe.status === "running"}
          className="px-3 py-1.5 rounded text-xs font-mono border border-emerald-500/40 bg-emerald-500/10 text-emerald-300 hover:bg-emerald-500/20 transition-colors disabled:opacity-50"
        >
          {probe.status === "running" ? "Testing..." : "Test Connection"}
        </button>
      </div>

      <div className="flex flex-wrap gap-1.5">
        {(Object.keys(snippets) as ToolTab[]).map((k) => (
          <button
            key={k}
            type="button"
            onClick={() => {
              setTab(k);
              setCopied(false);
            }}
            className={`px-3 py-1 rounded text-xs font-mono transition-colors ${
              tab === k
                ? "bg-emerald-500/15 text-emerald-300 border border-emerald-500/40"
                : "bg-stone-800/80 text-stone-400 border border-stone-700/60 hover:text-stone-200"
            }`}
          >
            {snippets[k].label}
          </button>
        ))}
      </div>

      <p className="text-xs text-stone-400">{active.hint}</p>

      <div className="relative">
        <pre className="bg-stone-950 border border-stone-800 rounded p-3 pr-20 text-xs font-mono text-emerald-300 overflow-x-auto leading-relaxed">
          {active.code}
        </pre>
        <button
          type="button"
          onClick={handleCopy}
          className="absolute top-2 right-2 px-2.5 py-1 rounded text-[11px] font-mono bg-stone-800 border border-stone-700 text-stone-200 hover:border-emerald-500/50 hover:text-emerald-300 transition-colors"
        >
          {copied ? "Copied!" : "Copy"}
        </button>
      </div>

      {probe.status !== "idle" && (
        <div
          className={`text-xs font-mono ${
            probe.status === "ok"
              ? "text-emerald-400"
              : probe.status === "err"
                ? "text-red-400"
                : "text-stone-400"
          }`}
        >
          {probe.detail}
        </div>
      )}
    </div>
  );
}

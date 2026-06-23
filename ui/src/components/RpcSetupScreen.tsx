import { useState } from "react";
import { API_BASE } from "../api/client/base";
import { openExternal } from "../utils/openExternal";

export function RpcSetupScreen({
  version,
}: {
  onComplete?: () => void;
  version?: string;
}) {
  const [url, setUrl] = useState("");
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  const [testing, setTesting] = useState(false);
  const [testResult, setTestResult] = useState<{
    ok: boolean;
    latency_ms?: number;
    chain_id?: string;
    error?: string;
  } | null>(null);

  const handleTest = async () => {
    setError("");
    setTestResult(null);
    const trimmed = url.trim();
    if (!trimmed) {
      setError("Please paste an RPC URL.");
      return;
    }
    if (!trimmed.startsWith("http://") && !trimmed.startsWith("https://")) {
      setError("URL must start with http:// or https://");
      return;
    }
    setTesting(true);
    try {
      const res = await fetch(API_BASE + "/admin/api/rpc/test", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ url: trimmed }),
      });
      const data = await res.json();
      setTestResult(data);
      if (!data.ok) {
        setError(data.error || "Endpoint test failed.");
      }
    } catch {
      setError("Connection error. Is Pistachio running?");
    } finally {
      setTesting(false);
    }
  };

  const handleSave = async () => {
    setError("");
    const trimmed = url.trim();
    if (!trimmed) {
      setError("Please paste an RPC URL.");
      return;
    }
    if (!trimmed.startsWith("http://") && !trimmed.startsWith("https://")) {
      setError("URL must start with http:// or https://");
      return;
    }
    setSaving(true);
    try {
      const res = await fetch(API_BASE + "/admin/api/rpc", {
        method: "PUT",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          endpoints: [
            {
              url: trimmed,
              label: "User RPC",
              priority: 0,
              capabilities: [],
            },
          ],
        }),
      });
      const data = await res.json();
      if (res.ok && data.saved) {
        // Trigger server restart so it picks up the new RPC
        try {
          await fetch(API_BASE + "/admin/api/setup/reload", {
            method: "POST",
          });
        } catch {}
        // Server will exit and restart -- poll until it's back
        let pollCount = 0;
        const poll = setInterval(async () => {
          pollCount++;
          try {
            const r = await fetch(API_BASE + "/inference/api/sdk/status");
            if (r.ok) {
              clearInterval(poll);
              window.location.reload();
            }
          } catch {}
          if (pollCount >= 30) {
            clearInterval(poll);
            setSaving(false);
            setError(
              "RPC saved but the app didn't restart automatically. Please close and reopen Pistachio.",
            );
          }
        }, 1000);
      } else {
        setError(data.error || "Failed to save endpoint.");
        setSaving(false);
      }
    } catch {
      setError("Connection error. Is Pistachio running?");
      setSaving(false);
    }
  };

  return (
    <div className="fixed inset-0 bg-black flex flex-col min-h-screen">
      <div className="flex-1 flex items-center justify-center">
        <div className="text-center max-w-lg mx-4">
          <img
            src="/logos/drm3-icon-transparent-white-consumer-128.png"
            alt="DRM3"
            className="mx-auto mb-8"
            style={{
              width: 64,
              height: 64,
              filter: "drop-shadow(0 0 6px rgba(34,197,94,0.3))",
            }}
          />
          <h1 className="text-white text-2xl font-bold mb-2">
            Base RPC Endpoint
          </h1>
          <p className="text-stone-300 text-base mb-8">
            Pistachio needs a Base RPC endpoint to read sessions from the
            blockchain. Public RPCs rate-limit too aggressively.
          </p>

          <div className="text-left mb-4 border border-stone-700 bg-stone-900/50 rounded-lg p-4 space-y-2">
            <p className="text-stone-300 text-sm font-medium">
              Quick setup (free, 2 minutes):
            </p>
            <div className="text-stone-400 text-xs space-y-1">
              <p>
                1. Create a free account at{" "}
                <button
                  onClick={() => openExternal("https://www.alchemy.com/")}
                  className="text-green-400 hover:text-green-300 underline cursor-pointer"
                >
                  alchemy.com
                </button>
              </p>
              <p>2. Create an app, select "Base Mainnet"</p>
              <p>3. Copy your HTTP URL and paste it below</p>
            </div>
          </div>

          <div className="text-left mb-6">
            <input
              type="text"
              value={url}
              onChange={(e) => {
                setUrl(e.target.value);
                setError("");
                setTestResult(null);
              }}
              onKeyDown={(e) => e.key === "Enter" && handleTest()}
              placeholder="https://base-mainnet.g.alchemy.com/v2/YOUR_KEY"
              className="w-full bg-stone-900 border border-stone-600 rounded-lg px-4 py-3 text-green-400 font-mono text-sm placeholder-stone-600 focus:border-green-500 focus:outline-none"
              autoFocus
              spellCheck={false}
              autoComplete="off"
            />
            {error && <p className="text-red-400 text-sm mt-2">{error}</p>}
            {testResult?.ok && (
              <p className="text-green-400 text-sm mt-2">
                Connected - chain {testResult.chain_id}, {testResult.latency_ms}
                ms latency
              </p>
            )}
          </div>

          <div className="flex gap-3">
            <button
              onClick={handleTest}
              disabled={testing || saving}
              className="flex-1 px-6 py-3 text-base font-mono tracking-wide text-green-400 bg-transparent border border-green-500 rounded-lg hover:bg-green-500/10 transition-colors font-bold disabled:opacity-50"
            >
              {testing ? "TESTING..." : "TEST"}
            </button>
            <button
              onClick={handleSave}
              disabled={saving || testing}
              className="flex-1 px-6 py-3 text-base font-mono tracking-wide text-black bg-green-500 rounded-lg hover:bg-green-400 transition-colors font-bold disabled:opacity-50"
            >
              {saving ? "SAVING..." : "SAVE & RESTART"}
            </button>
          </div>

          <div className="mt-4 text-left text-stone-500 text-xs space-y-1">
            <p className="text-stone-400 font-medium">
              Alternative: set via terminal
            </p>
            <code className="block bg-stone-900 border border-stone-700 rounded px-3 py-2 text-green-400 font-mono text-[11px]">
              pistachio config set rpc-url
              https://base-mainnet.g.alchemy.com/v2/YOUR_KEY
            </code>
            <p>
              Or save to{" "}
              <span className="font-mono text-stone-400">
                ~/.pistachio/config.toml
              </span>
              :
            </p>
            <code className="block bg-stone-900 border border-stone-700 rounded px-3 py-2 text-green-400 font-mono text-[11px]">
              rpc_url = "https://base-mainnet.g.alchemy.com/v2/YOUR_KEY"
            </code>
          </div>
        </div>
      </div>
      <div className="py-4 text-center">
        <p className="text-stone-400 text-sm font-mono">
          PISTACHIO {version ? `v${version}` : ""} · DRM3 LABS CORP.
        </p>
      </div>
    </div>
  );
}

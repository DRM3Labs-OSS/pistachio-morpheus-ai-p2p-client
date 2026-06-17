import { useState } from "react";
import { API_BASE } from "../api/client/base";
import { openExternal } from "../utils/openExternal";

export function WalletSetupScreen({
  version,
}: {
  onComplete?: () => void;
  version?: string;
}) {
  const [key, setKey] = useState("");
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  const [success, setSuccess] = useState("");

  const handleSubmit = async () => {
    setError("");
    const trimmed = key.trim();
    if (!trimmed) {
      setError("Please paste your private key.");
      return;
    }
    const clean = trimmed.startsWith("0x") ? trimmed.slice(2) : trimmed;
    if (clean.length !== 64 || !/^[0-9a-fA-F]+$/.test(clean)) {
      setError(
        "Invalid key. Expected 64 hex characters (with or without 0x prefix).",
      );
      return;
    }
    setSaving(true);
    try {
      const res = await fetch(API_BASE + "/admin/api/setup/private-key", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ key: trimmed }),
      });
      const data = await res.json();
      if (res.ok && data.success) {
        setSuccess(`Connected: ${data.wallet}. Restarting...`);
        // Trigger server restart so it picks up the new key
        setTimeout(async () => {
          try {
            await fetch(API_BASE + "/admin/api/setup/reload", {
              method: "POST",
            });
          } catch {}
          // Server will exit and restart — poll until it's back
          const poll = setInterval(async () => {
            try {
              const r = await fetch(API_BASE + "/admin/api/setup/diagnostic");
              if (r.ok) {
                clearInterval(poll);
                window.location.reload();
              }
            } catch {}
          }, 1000);
          setTimeout(() => clearInterval(poll), 30000);
        }, 500);
      } else {
        setError(data.error || "Failed to save key.");
      }
    } catch (e) {
      setError("Connection error. Is Pistachio running?");
    } finally {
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
          <h1 className="text-white text-2xl font-bold mb-2">Pistachio</h1>
          <p className="text-stone-300 text-base mb-8">
            Paste your Ethereum wallet private key to get started.
            <br />
            Your key is stored locally and never leaves this machine.
          </p>

          <div className="text-left mb-6">
            <input
              type="password"
              value={key}
              onChange={(e) => {
                setKey(e.target.value);
                setError("");
              }}
              onKeyDown={(e) => e.key === "Enter" && handleSubmit()}
              placeholder="0x..."
              className="w-full bg-stone-900 border border-stone-600 rounded-lg px-4 py-3 text-green-400 font-mono text-base placeholder-stone-600 focus:border-green-500 focus:outline-none"
              autoFocus
              spellCheck={false}
              autoComplete="off"
            />
            {error && <p className="text-red-400 text-sm mt-2">{error}</p>}
            {success && (
              <p className="text-green-400 text-sm mt-2">{success}</p>
            )}
          </div>

          <button
            onClick={handleSubmit}
            disabled={saving}
            className="w-full px-8 py-3 text-base font-mono tracking-wide text-black bg-green-500 rounded-lg hover:bg-green-400 transition-colors font-bold disabled:opacity-50"
          >
            {saving ? "CONNECTING..." : "CONNECT WALLET"}
          </button>

          <p className="text-stone-400 text-sm mt-6">
            Don't have a wallet? Install{" "}
            <button
              onClick={() => openExternal("https://metamask.io/")}
              className="text-green-400 hover:text-green-300 underline underline-offset-2 cursor-pointer"
            >
              MetaMask
            </button>
            , create a wallet, then export your private key.
          </p>

          <div className="mt-4 text-left text-stone-500 text-xs space-y-1">
            <p className="text-stone-400 font-medium">
              Alternative: set via terminal
            </p>
            <code className="block bg-stone-900 border border-stone-700 rounded px-3 py-2 text-green-400 font-mono text-[11px]">
              PISTACHIO_PRIVATE_KEY=0x... pistachio serve
            </code>
            <p>
              Or save to{" "}
              <span className="font-mono text-stone-400">
                ~/.pistachio/config.toml
              </span>
              :
            </p>
            <code className="block bg-stone-900 border border-stone-700 rounded px-3 py-2 text-green-400 font-mono text-[11px]">
              private_key = "0x..."
            </code>
          </div>

          <div className="mt-4 text-left border border-amber-500/30 bg-amber-500/5 rounded-lg p-4 space-y-2">
            <p className="text-red-400 font-semibold text-xs">
              Required: Set up a free Alchemy RPC key
            </p>
            <p className="text-stone-400 text-xs leading-relaxed">
              Pistachio requires a Base RPC endpoint. Public RPCs rate-limit too
              aggressively. A free{" "}
              <button
                onClick={() => openExternal("https://www.alchemy.com/")}
                className="text-green-400 hover:text-green-300 underline cursor-pointer font-medium"
              >
                Alchemy
              </button>{" "}
              account takes 2 minutes.
            </p>
            <div className="text-stone-500 text-[11px] space-y-1">
              <p>
                1. Go to{" "}
                <button
                  onClick={() => openExternal("https://www.alchemy.com/")}
                  className="text-green-400 hover:text-green-300 underline cursor-pointer"
                >
                  alchemy.com
                </button>
                , create a free account
              </p>
              <p>2. Create an app, select "Base Mainnet"</p>
              <p>3. Copy your API key and run in Terminal:</p>
            </div>
            <code className="block bg-stone-900 border border-stone-700 rounded px-3 py-2 text-green-400 font-mono text-[11px]">
              pistachio config set rpc-url
              https://base-mainnet.g.alchemy.com/v2/YOUR_KEY
            </code>
            <p className="text-stone-600 text-[10px]">
              Verify with <span className="text-stone-500">pistachio info</span>
              . Restart Pistachio after adding.
            </p>
          </div>

          {/* Alpha disclaimer */}
          <div className="mt-8 border border-stone-800 rounded-lg p-4 text-left">
            <p className="text-amber-500/80 text-[10px] uppercase tracking-wider font-bold mb-2">
              Alpha Software
            </p>
            <p className="text-stone-500 text-xs leading-relaxed">
              Pistachio is in alpha testing. This software interacts with
              blockchain smart contracts using your private key. DRM3 Labs Corp.
              is not responsible for any loss of tokens, funds, or digital
              assets. Use at your own risk.
            </p>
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

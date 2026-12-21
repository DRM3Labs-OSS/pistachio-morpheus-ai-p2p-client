import { SetupScreen } from "./SetupScreen";
import { useEffect, useState } from "react";
import { API_BASE } from "../api/client/base";
import { csrfHeaders } from "../api/client/csrf";
import { openExternal } from "../utils/openExternal";

type SetupMode = "generate" | "import";

interface GeneratedWallet {
  address: string;
  privateKey: string;
}

const AERODROME_MOR_URL =
  "https://aerodrome.finance/swap?from=eth&to=0x7431aDa8a591C955a994a21710752EF9b882b8e3";

export function WalletSetupScreen({
  version,
}: {
  onComplete?: () => void;
  version?: string;
}) {
  const [tab, setTab] = useState<SetupMode>("generate");
  const [keychainSupported, setKeychainSupported] = useState(false);
  const [useKeychain, setUseKeychain] = useState(true);

  // Generate flow state
  const [generated, setGenerated] = useState<GeneratedWallet | null>(null);
  const [generating, setGenerating] = useState(false);
  const [showKey, setShowKey] = useState(false);
  const [backedUp, setBackedUp] = useState(false);
  const [copiedField, setCopiedField] = useState<string>("");

  // Import flow state
  const [importKey, setImportKey] = useState("");

  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  const [success, setSuccess] = useState("");

  useEffect(() => {
    fetch(API_BASE + "/inference/api/sdk/status")
      .then((r) => (r.ok ? r.json() : null))
      .then((d) => {
        if (d && typeof d.keychainSupported === "boolean") {
          setKeychainSupported(d.keychainSupported);
          setUseKeychain(d.keychainSupported);
        }
      })
      .catch(() => {});
  }, []);

  const copyText = (label: string, text: string) => {
    navigator.clipboard.writeText(text).catch(() => {});
    setCopiedField(label);
    setTimeout(() => setCopiedField(""), 1800);
  };

  const downloadBackup = (wallet: GeneratedWallet) => {
    const content = [
      "PISTACHIO STAKING WALLET BACKUP (BASE MAINNET)",
      "==============================================",
      `Address:     ${wallet.address}`,
      `Private Key: ${wallet.privateKey}`,
      "",
      "Keep this file offline in a password manager or encrypted vault.",
      "Anyone with this private key controls funds in this wallet.",
    ].join("\n");
    const blob = new Blob([content], { type: "text/plain;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `pistachio-wallet-${wallet.address.slice(0, 10)}.txt`;
    a.click();
    URL.revokeObjectURL(url);
  };

  const handleGenerate = async () => {
    setError("");
    setGenerating(true);
    try {
      const path = "/admin/api/setup/generate-wallet";
      const res = await fetch(API_BASE + path, {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          ...(await csrfHeaders(path, "POST")),
        },
        body: "{}",
      });
      const data = await res.json();
      if (res.ok && data.address && data.privateKey) {
        setGenerated({ address: data.address, privateKey: data.privateKey });
        setBackedUp(false);
        setShowKey(false);
        if (typeof data.keychainSupported === "boolean") {
          setKeychainSupported(data.keychainSupported);
        }
      } else {
        setError(data.error || "Failed to generate wallet.");
      }
    } catch {
      setError("Connection error. Is Pistachio running?");
    } finally {
      setGenerating(false);
    }
  };

  const saveAndReload = async (rawKey: string) => {
    setError("");
    const trimmed = rawKey.trim();
    if (!trimmed) {
      setError("Please provide a private key.");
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
      const path = "/admin/api/setup/private-key";
      const res = await fetch(API_BASE + path, {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          ...(await csrfHeaders(path, "POST")),
        },
        body: JSON.stringify({
          key: trimmed,
          storage: keychainSupported && useKeychain ? "keychain" : "config",
        }),
      });
      const data = await res.json();
      if (res.ok && data.success) {
        const storageLabel =
          data.storage === "keychain"
            ? "macOS Keychain"
            : "~/.pistachio/config.toml";
        setSuccess(
          `Saved to ${storageLabel} (${data.wallet}). Launching Pistachio...`,
        );
        setTimeout(async () => {
          try {
            const reloadPath = "/admin/api/setup/reload";
            await fetch(API_BASE + reloadPath, {
              method: "POST",
              headers: await csrfHeaders(reloadPath, "POST"),
            });
          } catch {}
          const poll = setInterval(async () => {
            try {
              const r = await fetch(API_BASE + "/inference/api/sdk/status");
              if (r.ok) {
                const s = await r.json();
                if (s.hasWallet) {
                  clearInterval(poll);
                  window.location.reload();
                }
              }
            } catch {}
          }, 1000);
          setTimeout(() => clearInterval(poll), 30000);
        }, 500);
      } else {
        setError(data.error || "Failed to save key.");
      }
    } catch {
      setError("Connection error. Is Pistachio running?");
    } finally {
      setSaving(false);
    }
  };

  return (
    <SetupScreen version={version}>
      <h1 className="text-white text-2xl font-bold mb-1">
        Welcome to Pistachio
      </h1>
      <p className="text-stone-400 text-sm mb-6">
        Non-custodial Morpheus P2P gateway on Base. Keys stay strictly on this
        device.
      </p>

      {/* Mode tabs */}
      <div className="grid grid-cols-2 gap-2 mb-5 bg-stone-900 p-1 rounded-lg border border-stone-800">
        <button
          type="button"
          onClick={() => {
            setTab("generate");
            setError("");
          }}
          className={`py-2 px-3 rounded text-xs font-mono uppercase tracking-wider font-semibold transition-colors ${
            tab === "generate"
              ? "bg-emerald-500/20 text-emerald-300 border border-emerald-500/40"
              : "text-stone-400 hover:text-stone-200"
          }`}
        >
          Create New Wallet
        </button>
        <button
          type="button"
          onClick={() => {
            setTab("import");
            setError("");
          }}
          className={`py-2 px-3 rounded text-xs font-mono uppercase tracking-wider font-semibold transition-colors ${
            tab === "import"
              ? "bg-emerald-500/20 text-emerald-300 border border-emerald-500/40"
              : "text-stone-400 hover:text-stone-200"
          }`}
        >
          Import Existing Key
        </button>
      </div>

      {/* CREATE NEW WALLET TAB */}
      {tab === "generate" && (
        <div className="text-left space-y-4">
          {!generated ? (
            <div className="border border-stone-800 bg-stone-900/70 rounded-lg p-5 space-y-4">
              <p className="text-stone-300 text-sm leading-relaxed">
                Generate a fresh Base mainnet staking wallet locally using your
                OS cryptographic RNG. You will back up the private key before
                saving.
              </p>
              <button
                type="button"
                onClick={handleGenerate}
                disabled={generating}
                className="w-full px-6 py-3 text-sm font-mono tracking-wide text-black bg-emerald-400 rounded-lg hover:bg-emerald-300 transition-colors font-bold disabled:opacity-50"
              >
                {generating ? "GENERATING..." : "GENERATE STAKING WALLET"}
              </button>
            </div>
          ) : (
            <div className="border border-emerald-500/30 bg-stone-900/80 rounded-lg p-4 space-y-4">
              <div>
                <div className="flex items-center justify-between mb-1">
                  <span className="text-[11px] font-mono uppercase tracking-wider text-stone-400">
                    Base Wallet Address
                  </span>
                  <button
                    type="button"
                    onClick={() => copyText("address", generated.address)}
                    className="text-[11px] font-mono text-emerald-400 hover:text-emerald-300"
                  >
                    {copiedField === "address" ? "Copied!" : "Copy"}
                  </button>
                </div>
                <code className="block bg-black border border-stone-700 rounded px-3 py-2 text-emerald-300 font-mono text-xs break-all">
                  {generated.address}
                </code>
              </div>

              <div>
                <div className="flex items-center justify-between mb-1">
                  <span className="text-[11px] font-mono uppercase tracking-wider text-amber-400">
                    Private Key (Back Up Now)
                  </span>
                  <div className="flex items-center gap-3">
                    <button
                      type="button"
                      onClick={() => setShowKey((v) => !v)}
                      className="text-[11px] font-mono text-stone-400 hover:text-stone-200"
                    >
                      {showKey ? "Hide" : "Reveal"}
                    </button>
                    <button
                      type="button"
                      onClick={() => copyText("key", generated.privateKey)}
                      className="text-[11px] font-mono text-emerald-400 hover:text-emerald-300"
                    >
                      {copiedField === "key" ? "Copied!" : "Copy"}
                    </button>
                    <button
                      type="button"
                      onClick={() => downloadBackup(generated)}
                      className="text-[11px] font-mono text-amber-400 hover:text-amber-300"
                    >
                      Download .txt
                    </button>
                  </div>
                </div>
                <code className="block bg-black border border-amber-500/30 rounded px-3 py-2 text-amber-200 font-mono text-xs break-all">
                  {showKey
                    ? generated.privateKey
                    : "0x••••••••••••••••••••••••••••••••••••••••••••••••••••••••••••••••"}
                </code>
              </div>

              {keychainSupported && (
                <label className="flex items-start gap-2.5 text-xs text-stone-300 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={useKeychain}
                    onChange={(e) => setUseKeychain(e.target.checked)}
                    className="mt-0.5 accent-emerald-400"
                  />
                  <span>
                    Store private key in{" "}
                    <strong className="text-emerald-300">macOS Keychain</strong>{" "}
                    (no plaintext key in{" "}
                    <code className="text-stone-400">config.toml</code>)
                  </span>
                </label>
              )}

              <label className="flex items-start gap-2.5 text-xs text-stone-300 cursor-pointer">
                <input
                  type="checkbox"
                  checked={backedUp}
                  onChange={(e) => setBackedUp(e.target.checked)}
                  className="mt-0.5 accent-emerald-400"
                />
                <span>
                  I have securely backed up this private key. I understand
                  Pistachio is non-custodial and cannot recover lost keys.
                </span>
              </label>

              <button
                type="button"
                onClick={() => saveAndReload(generated.privateKey)}
                disabled={saving || !backedUp}
                className="w-full px-6 py-3 text-sm font-mono tracking-wide text-black bg-emerald-400 rounded-lg hover:bg-emerald-300 transition-colors font-bold disabled:opacity-40"
              >
                {saving ? "SAVING & LAUNCHING..." : "SAVE & LAUNCH PISTACHIO"}
              </button>
            </div>
          )}
        </div>
      )}

      {/* IMPORT EXISTING KEY TAB */}
      {tab === "import" && (
        <div className="text-left space-y-4">
          <div>
            <input
              type="password"
              value={importKey}
              onChange={(e) => {
                setImportKey(e.target.value);
                setError("");
              }}
              onKeyDown={(e) => e.key === "Enter" && saveAndReload(importKey)}
              placeholder="0x... (64 hex chars)"
              className="w-full bg-stone-900 border border-stone-600 rounded-lg px-4 py-3 text-emerald-400 font-mono text-sm placeholder-stone-600 focus:border-emerald-500 focus:outline-none"
              spellCheck={false}
              autoComplete="off"
            />
          </div>

          {keychainSupported && (
            <label className="flex items-start gap-2.5 text-xs text-stone-300 cursor-pointer">
              <input
                type="checkbox"
                checked={useKeychain}
                onChange={(e) => setUseKeychain(e.target.checked)}
                className="mt-0.5 accent-emerald-400"
              />
              <span>
                Store private key in{" "}
                <strong className="text-emerald-300">macOS Keychain</strong>{" "}
                instead of plaintext{" "}
                <code className="text-stone-400">~/.pistachio/config.toml</code>
              </span>
            </label>
          )}

          <button
            type="button"
            onClick={() => saveAndReload(importKey)}
            disabled={saving}
            className="w-full px-6 py-3 text-sm font-mono tracking-wide text-black bg-emerald-400 rounded-lg hover:bg-emerald-300 transition-colors font-bold disabled:opacity-50"
          >
            {saving ? "CONNECTING..." : "CONNECT WALLET"}
          </button>

          <div className="text-stone-500 text-xs space-y-1">
            <p className="text-stone-400 font-medium">Or pass via terminal:</p>
            <code className="block bg-stone-900 border border-stone-700 rounded px-3 py-2 text-emerald-400 font-mono text-[11px]">
              PISTACHIO_PRIVATE_KEY=0x... pistachio serve
            </code>
          </div>
        </div>
      )}

      {error && <p className="text-red-400 text-sm mt-3 text-left">{error}</p>}
      {success && (
        <p className="text-emerald-400 text-sm mt-3 text-left">{success}</p>
      )}

      {/* Funding + Free RPC card */}
      <div className="mt-6 text-left border border-emerald-500/25 bg-emerald-500/5 rounded-lg p-4 space-y-2">
        <p className="text-emerald-400 font-semibold text-xs font-mono uppercase tracking-wider">
          Ready Out of the Box · $0/mo Base RPC Included
        </p>
        <p className="text-stone-300 text-xs leading-relaxed">
          Pistachio ships with a built-in 10-peer free Base mainnet RPC pool
          (powered by <span className="font-mono">drm3-rpc-pool</span>) — no
          Alchemy key required. To open staked inference lanes, fund your Base
          wallet with ~<strong className="text-white">0.002 ETH</strong> (gas)
          and <strong className="text-white">6+ MOR</strong> (refundable stake).
        </p>
        <div className="flex flex-wrap gap-3 pt-1">
          <button
            type="button"
            onClick={() => openExternal(AERODROME_MOR_URL)}
            className="text-xs font-mono text-emerald-400 hover:text-emerald-300 underline underline-offset-2 cursor-pointer"
          >
            Swap ETH → MOR on Aerodrome ↗
          </button>
          <button
            type="button"
            onClick={() => openExternal("https://morscan.io")}
            className="text-xs font-mono text-stone-400 hover:text-stone-200 underline underline-offset-2 cursor-pointer"
          >
            Browse Live Providers on MorScan ↗
          </button>
        </div>
      </div>

      {/* Risk disclaimer */}
      <div className="mt-5 border border-stone-800 rounded-lg p-3.5 text-left">
        <p className="text-amber-500/80 text-[10px] uppercase tracking-wider font-bold mb-1">
          Disclaimer
        </p>
        <p className="text-stone-500 text-xs leading-relaxed">
          Non-custodial open-source software interacting with Base smart
          contracts using your local private key. Software provided &ldquo;as
          is&rdquo; without warranty. Not financial advice.
        </p>
      </div>
    </SetupScreen>
  );
}

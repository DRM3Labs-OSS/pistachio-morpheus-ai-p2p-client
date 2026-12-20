/**
 * Instance Banner
 *
 * Shows the gateway instance identity at the top of the UI.
 * - demo: green "LIVE DEMO" with pulsing badge + Get Pistachio / Get MOR links
 * - prod: subtle stone "PROD" label
 * - custom: shows the instance name
 * - local (not gateway): hidden
 */

import { useDataStore } from "../stores/dataStore";

export function ApiKeyBanner() {
  const sdkStatus = useDataStore((s) => s.sdkStatus);

  if (!sdkStatus || !sdkStatus.isGateway) return null;

  const instance = sdkStatus.instance || "demo";
  const isDemo = instance === "demo";

  const isProd = instance === "prod";

  const colors = isDemo
    ? {
        label: "text-cyan-400 animate-pulse",
        pipe: "text-cyan-500/70",
        desc: "text-cyan-300/80",
        border: "rgba(0,60,80,0.6)",
        dot: "bg-cyan-400",
      }
    : isProd
      ? {
          label: "text-green-400",
          pipe: "text-green-500/70",
          desc: "text-green-300/80",
          border: "rgba(34,197,94,0.4)",
          dot: "bg-green-400",
        }
      : {
          label: "text-violet-400",
          pipe: "text-violet-500/70",
          desc: "text-violet-300/80",
          border: "rgba(139,92,246,0.4)",
          dot: "bg-violet-400",
        };

  return (
    <div
      className="border-b px-4 py-2 text-sm"
      style={{ borderColor: colors.border, background: "transparent" }}
    >
      <div className="max-w-7xl mx-auto flex items-center gap-3">
        <span className={`${colors.dot} rounded-full w-2 h-2 inline-block`} />
        <span className={`font-mono text-xs tracking-widest ${colors.label}`}>
          {instance.toUpperCase()}
        </span>
        <span className={`font-mono text-xs ${colors.pipe}`}>|</span>
        <span className={`text-xs ${colors.desc}`}>
          Pistachio: Staked Inference Consumer and Gateway
        </span>
        <span className="flex-1" />
        {isDemo && (
          <>
            <a
              href="https://github.com/DRM3Labs-OSS/pistachio-morpheus-ai-p2p-client"
              target="_blank"
              rel="noopener noreferrer"
              className="text-green-400 hover:text-green-300 font-mono text-xs border border-green-800 hover:border-green-600 px-3 py-1 rounded transition-colors"
            >
              Get Pistachio
            </a>
            <a
              href="https://aerodrome.finance/swap?from=eth&to=0x7431aDa8a591C955a994a21710752EF9b882b8e3"
              target="_blank"
              rel="noopener noreferrer"
              className="text-stone-400 hover:text-stone-300 font-mono text-xs border border-stone-700 hover:border-stone-500 px-3 py-1 rounded transition-colors"
            >
              Get MOR
            </a>
          </>
        )}
      </div>
    </div>
  );
}

/**
 * Inline gate for features that require a DRM3 API key (auto-provisioned).
 * Wraps content and shows a locked overlay when staking wallet is missing.
 */
export function RequiresApiKey({
  children,
  feature,
}: {
  children: React.ReactNode;
  feature?: string;
}) {
  const sdkStatus = useDataStore((s) => s.sdkStatus);

  // Local mode: the wallet is the identity, no API key needed. Pass through.
  if (!sdkStatus || sdkStatus.hasApiKey || !sdkStatus.isGateway) {
    return <>{children}</>;
  }

  return (
    <div className="relative">
      <div className="opacity-40 pointer-events-none select-none">
        {children}
      </div>
      <div className="absolute inset-0 flex items-center justify-center bg-stone-900/60 rounded-lg">
        <div className="text-center p-6">
          <div className="text-2xl mb-2">&#128274;</div>
          <p className="text-stone-300 font-medium mb-1">
            {feature
              ? `${feature} requires a staking wallet`
              : "Staking wallet required"}
          </p>
          <p className="text-stone-400 text-sm">
            Run:{" "}
            <code className="text-green-400">
              pistachio config set private-key
            </code>
          </p>
        </div>
      </div>
    </div>
  );
}

/**
 * Inline gate for features that require a staking wallet.
 */
export function RequiresWallet({
  children,
  feature,
}: {
  children: React.ReactNode;
  feature?: string;
}) {
  const sdkStatus = useDataStore((s) => s.sdkStatus);

  if (!sdkStatus || sdkStatus.hasWallet) {
    return <>{children}</>;
  }

  return (
    <div className="relative">
      <div className="opacity-40 pointer-events-none select-none">
        {children}
      </div>
      <div className="absolute inset-0 flex items-center justify-center bg-stone-900/60 rounded-lg">
        <div className="text-center p-6">
          <div className="text-2xl mb-2">&#128273;</div>
          <p className="text-stone-300 font-medium mb-1">
            {feature
              ? `${feature} requires a staking wallet`
              : "Staking wallet required"}
          </p>
          <p className="text-stone-400 text-sm">
            Run:{" "}
            <code className="text-green-400">
              pistachio config set private-key
            </code>
          </p>
        </div>
      </div>
    </div>
  );
}

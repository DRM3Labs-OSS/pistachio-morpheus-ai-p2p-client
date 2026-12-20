/**
 * Top bar of the dashboard — wallet address link + chain sync indicator.
 */

export function WalletStatusBar({
  walletAddress,
  chainHealth,
  health,
}: {
  walletAddress: string | undefined;
  chainHealth: string;
  health: any;
}) {
  return (
    <div className="flex items-center justify-between min-w-0 gap-3">
      <div className="flex items-center gap-3 min-w-0 flex-1">
        {walletAddress ? (
          <a
            href={`https://basescan.org/address/${walletAddress}`}
            target="_blank"
            rel="noopener noreferrer"
            className="flex items-center gap-2.5 text-stone-300 hover:text-white px-2 py-1 -ml-2 rounded-md hover:bg-stone-800/60 transition-colors duration-150 min-w-0"
          >
            <div className="w-8 h-8 rounded-md bg-gradient-to-br from-[#05A154]/20 to-[#05A154]/5 border border-[#05A154]/25 flex items-center justify-center flex-shrink-0">
              <svg
                className="w-4 h-4 text-[#05A154]"
                fill="none"
                stroke="currentColor"
                viewBox="0 0 24 24"
              >
                <path
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  strokeWidth={2}
                  d="M3 10h18M7 15h1m4 0h1m-7 4h12a3 3 0 003-3V8a3 3 0 00-3-3H6a3 3 0 00-3 3v8a3 3 0 003 3z"
                />
              </svg>
            </div>
            <span className="font-mono text-sm">
              {walletAddress.slice(0, 6)}...{walletAddress.slice(-4)}
            </span>
          </a>
        ) : (
          <span className="text-stone-500 text-sm">
            Connect a wallet to get started
          </span>
        )}
      </div>
      <div className="flex items-center gap-2 flex-shrink-0 bg-stone-900/80 border border-stone-700/50 rounded-md px-2.5 py-1">
        {chainHealth === "down" ? (
          <>
            <span className="w-2 h-2 rounded-full bg-red-500" />
            <span className="text-xs text-stone-500">Disconnected</span>
          </>
        ) : (
          (() => {
            const behind =
              (health as any)?.dependencies?.chain?.blocksBehind ??
              (health as any)?.extended?.blocksBehind;
            const pct =
              behind != null
                ? Math.max(
                    0,
                    Math.min(100, Math.round(100 - (behind / 50) * 100)),
                  )
                : 100;
            return (
              <>
                <div className="w-16 h-2 rounded-full bg-stone-700 overflow-hidden">
                  <div
                    className="h-full bg-[#05A154] rounded-full transition-all duration-500"
                    style={{ width: `${pct}%` }}
                  />
                </div>
                <span className="text-xs text-stone-500">
                  {behind != null && behind > 0 ? `-${behind} blk` : "Synced"}
                </span>
              </>
            );
          })()
        )}
      </div>
    </div>
  );
}

interface StageStatusProps {
  stage?: string;
  phase: string;
  bootStatus?: string;
  onWalletRetry?: () => void;
}

export function StageStatus({
  stage,
  phase,
  bootStatus,
  onWalletRetry,
}: StageStatusProps) {
  if (stage === "wallet") {
    return (
      <div className="text-center max-w-sm mx-4 mt-2">
        <p
          className="font-mono text-sm text-amber-400/90 tracking-wider mb-4"
          style={{ textShadow: "0 0 5px #f59e0b" }}
        >
          STAKING WALLET REQUIRED
        </p>
        <div className="bg-black/60 border border-green-500/20 rounded-lg p-4 text-left mb-4">
          <p className="text-stone-500 text-[10px] font-mono mb-2">
            RUN IN YOUR TERMINAL:
          </p>
          <code className="text-green-400 text-xs font-mono">
            pistachio config set private-key
          </code>
          <p className="text-stone-400 text-[10px] font-mono mt-3">
            OR SET IN .env:
          </p>
          <code className="text-green-400 text-xs font-mono">
            PISTACHIO_PRIVATE_KEY=0x...
          </code>
        </div>
        <button
          onClick={onWalletRetry}
          className="px-5 py-2 text-xs font-mono tracking-wider bg-green-500/20 text-green-400 border border-green-500/30 rounded hover:bg-green-500/30 transition-colors"
        >
          RETRY
        </button>
      </div>
    );
  }

  return (
    <p
      className="font-mono text-sm text-green-400/70 tracking-wider"
      style={{ textShadow: "0 0 5px #15803d" }}
    >
      {bootStatus || (phase === "fadeout" ? "READY" : "INITIALIZING...")}
    </p>
  );
}

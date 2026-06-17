import { Link } from "react-router-dom";
import { Card } from "../../components/Card";
import { RequiresApiKey } from "../../components/ApiKeyGate";

/** Loading skeleton shown while sessions hydrate. */
export function ChatLoadingState() {
  return (
    <RequiresApiKey feature="Chat">
      <div className="flex-1 min-h-0 flex flex-col gap-4 p-4">
        <div className="flex items-center justify-between">
          <div>
            <div className="h-7 w-24 bg-stone-700/60 rounded animate-pulse" />
            <div className="h-4 w-48 bg-stone-800/60 rounded animate-pulse mt-2" />
          </div>
          <div className="h-8 w-32 bg-stone-700/60 rounded-lg animate-pulse" />
        </div>
        <Card className="flex-1">
          <div className="p-6 space-y-4">
            <div className="h-4 w-3/4 bg-stone-700/40 rounded animate-pulse" />
            <div className="h-4 w-1/2 bg-stone-700/40 rounded animate-pulse" />
            <div className="h-4 w-2/3 bg-stone-700/40 rounded animate-pulse" />
          </div>
        </Card>
      </div>
    </RequiresApiKey>
  );
}

/** Empty state shown when no sessions are staked. */
export function ChatEmptyState({ viewMode }: { viewMode: string }) {
  return (
    <RequiresApiKey feature="Chat">
      <div className="flex-1 min-h-0 flex flex-col items-center justify-center">
        <div className="text-center max-w-md mx-4">
          <div className="text-5xl mb-6">&#128172;</div>
          <h1 className="text-2xl font-bold text-white mb-3">
            Ready to chat with AI?
          </h1>
          <p className="text-stone-400 text-base mb-8">
            Stake MOR as collateral to open an inference session. Your MOR
            returns in full when the session closes — the only cost is ETH gas.
          </p>
          <Link
            to={viewMode === "admin" ? "/admin/stake-plans" : "/inference"}
            className="inline-block px-8 py-3 text-sm font-bold text-black bg-green-500 rounded-lg hover:bg-green-400 transition-colors"
          >
            Go to Stake Plans
          </Link>
          <p className="text-stone-400 text-xs mt-6">
            MOR is collateral, not payment. Sessions auto-renew. Reclaim
            anytime.
          </p>
        </div>
      </div>
    </RequiresApiKey>
  );
}

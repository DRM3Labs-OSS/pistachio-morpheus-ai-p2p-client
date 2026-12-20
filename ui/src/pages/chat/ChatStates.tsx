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
      <div className="flex-1 min-h-0 flex flex-col items-center justify-center animate-fade-in">
        <div className="text-center max-w-md mx-4 rounded-xl border border-stone-700/60 bg-stone-900/80 p-8">
          <div className="w-12 h-12 rounded-lg bg-green-500/10 border border-green-500/25 text-green-400 flex items-center justify-center mx-auto mb-5">
            <svg
              className="w-6 h-6"
              fill="none"
              stroke="currentColor"
              viewBox="0 0 24 24"
            >
              <path
                strokeLinecap="round"
                strokeLinejoin="round"
                strokeWidth={1.75}
                d="M8 12h.01M12 12h.01M16 12h.01M21 12c0 4.418-4.03 8-9 8a9.863 9.863 0 01-4.255-.949L3 20l1.395-3.72C3.512 15.042 3 13.574 3 12c0-4.418 4.03-8 9-8s9 3.582 9 8z"
              />
            </svg>
          </div>
          <h1 className="text-xl font-bold text-white mb-2">
            Ready to start chatting
          </h1>
          <p className="text-stone-400 text-sm leading-relaxed mb-6">
            Stake a small amount of MOR as refundable collateral to open a P2P
            inference lane. Your MOR returns in full after the session expires —
            only Base gas is spent.
          </p>
          <div className="flex flex-wrap items-center justify-center gap-2.5">
            <Link
              to={`/${viewMode}/sessions`}
              className="inline-flex items-center justify-center px-5 py-2.5 text-sm font-semibold text-white bg-green-600 rounded-md hover:bg-green-500 transition-all duration-150 active:scale-[0.99]"
            >
              Open a Session
            </Link>
            <Link
              to={`/${viewMode}/stake-plans`}
              className="inline-flex items-center justify-center px-5 py-2.5 text-sm font-medium text-stone-200 bg-stone-800 border border-stone-700 rounded-md hover:bg-stone-700 transition-all duration-150 active:scale-[0.99]"
            >
              Auto-Staker Plans
            </Link>
          </div>
          <p className="text-stone-500 text-xs mt-5">
            MOR is collateral, not payment. Auto-reclaim returns expired stakes.
          </p>
        </div>
      </div>
    </RequiresApiKey>
  );
}

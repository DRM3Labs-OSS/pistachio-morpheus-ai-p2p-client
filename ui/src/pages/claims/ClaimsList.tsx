import { Card, CardContent, CardHeader } from "../../components/Card";
import { type Claim, timeAgo, timeLeft } from "./types";

export function ClaimsList({
  claims,
  selectedClaim,
  setSelectedClaim,
  releaseClaim,
}: {
  claims: Claim[];
  selectedClaim: string | null;
  setSelectedClaim: (id: string | null) => void;
  releaseClaim: (id: string) => void;
}) {
  return (
    <Card>
      <CardHeader
        title={`Active Claims (${claims.length})`}
        subtitle="Click to filter events"
      />
      <CardContent className="space-y-1 max-h-[60vh] overflow-y-auto">
        <button
          onClick={() => setSelectedClaim(null)}
          className={`w-full text-left px-3 py-2 text-xs font-mono border transition-colors ${
            !selectedClaim
              ? "bg-cyan-900/20 border-cyan-500/50 text-cyan-400"
              : "border-stone-700 hover:border-stone-600 text-stone-400"
          }`}
        >
          ALL CLAIMS
        </button>

        {claims.length === 0 && (
          <div className="text-center py-8 text-stone-600 text-sm">
            No active claims
          </div>
        )}

        {claims.map((c) => {
          const isSelected = selectedClaim === c.claim_id;
          const isExpired = c.expires_at < Date.now() / 1000;
          const idleLeft =
            c.idle_timeout_secs - (Date.now() / 1000 - c.last_used_at);
          return (
            <button
              key={c.claim_id}
              onClick={() => setSelectedClaim(isSelected ? null : c.claim_id)}
              className={`w-full text-left px-3 py-2 border transition-colors ${
                isSelected
                  ? "bg-cyan-900/20 border-cyan-500/50"
                  : "border-stone-800 hover:border-stone-700"
              }`}
            >
              <div className="flex items-center justify-between">
                <span className="font-mono text-xs text-stone-300">
                  {c.claim_id}
                </span>
                <button
                  onClick={(e) => {
                    e.stopPropagation();
                    releaseClaim(c.claim_id);
                  }}
                  className="text-[9px] px-1.5 py-0.5 bg-red-900/30 text-red-400 border border-red-800/50 hover:bg-red-900/50"
                >
                  RELEASE
                </button>
              </div>
              <div className="text-[10px] text-stone-500 mt-1">
                session: {c.session_id.slice(0, 10)}...{c.session_id.slice(-4)}
              </div>
              <div className="flex items-center justify-between mt-1">
                <span className="text-[10px] text-stone-500">
                  key: {c.api_key_id.slice(0, 12)}...
                </span>
                <span
                  className={`text-[10px] font-mono ${isExpired ? "text-red-400" : "text-green-400"}`}
                >
                  {isExpired ? "EXPIRED" : timeLeft(c.expires_at)}
                </span>
              </div>
              <div className="flex items-center gap-3 mt-1 text-[10px]">
                <span className="text-green-400">{c.requests_count} req</span>
                {c.errors_count > 0 && (
                  <span className="text-red-400">{c.errors_count} err</span>
                )}
                <span
                  className={
                    idleLeft < 60 ? "text-amber-400" : "text-stone-600"
                  }
                >
                  idle: {Math.max(0, Math.floor(idleLeft))}s
                </span>
                <span className="text-stone-600">
                  claimed {timeAgo(c.claimed_at)}
                </span>
              </div>
            </button>
          );
        })}
      </CardContent>
    </Card>
  );
}

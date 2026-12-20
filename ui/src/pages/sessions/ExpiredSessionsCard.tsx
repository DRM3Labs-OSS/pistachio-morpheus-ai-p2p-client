import { Card, CardContent, CardHeader } from "../../components/Card";
import { Button } from "../../components/Button";
import { MOR_COLORS } from "../../lib/morColors";
import { useDataStore } from "../../stores/dataStore";
import { fetchApi } from "../../api/client";

function AutoReclaimToggle() {
  const autoReclaim = useDataStore((s) => s.autoReclaimEnabled);

  const toggle = async () => {
    const next = !autoReclaim;
    await fetchApi("/api/preferences", {
      method: "PUT",
      body: JSON.stringify({ auto_reclaim: next ? "true" : "false" }),
    });
    useDataStore.setState({ autoReclaimEnabled: next });
  };

  return (
    <button
      onClick={toggle}
      className={`flex items-center gap-2 px-3 py-1.5 rounded border text-xs font-medium transition-colors ${
        autoReclaim
          ? "border-green-500/40 text-green-400 bg-green-500/10 hover:bg-green-500/20"
          : "border-stone-600 text-stone-400 hover:text-stone-300 hover:border-stone-500"
      }`}
      title={autoReclaim ? "Auto-reclaim is ON. Expired sessions close automatically. Click to disable." : "Auto-reclaim is OFF. Click to enable."}
    >
      <span className={`w-1.5 h-1.5 rounded-full ${autoReclaim ? "bg-green-400" : "bg-stone-600"}`} />
      Auto-reclaim {autoReclaim ? "ON" : "OFF"}
    </button>
  );
}

interface ExpiredSession {
  sessionId: string;
  modelId: string;
  modelName: string;
  stakeMor: string;
  expiredHoursAgo: number;
  source?: "receipt" | "chain" | "chain_only";
  modelUnknown?: boolean;
}

interface ExpiredSessionsCardProps {
  expiredSessions: ExpiredSession[];
  expiredLoading?: boolean;
  totalReclaimable: string;
  hasReclaimableMor?: boolean;
  onReclaimAll: () => void;
  reclaiming: boolean;
  closingExpiredId?: string | null;
  onCloseExpired: (sessionId: string) => void;
}

export function ExpiredSessionsCard({
  expiredSessions,
  totalReclaimable,
  hasReclaimableMor,
  onReclaimAll,
  reclaiming,
  onCloseExpired,
}: ExpiredSessionsCardProps) {
  const hasReclaimable = hasReclaimableMor ?? expiredSessions.length > 0;
  if (expiredSessions.length === 0) return null;

  return (
    <Card>
      <CardHeader>
        <div className="flex items-center justify-between">
          <div>
            <span className="text-stone-200 font-semibold">Reclaimable</span>
            <span className="text-stone-500 text-xs ml-2">
              {expiredSessions.length} session{expiredSessions.length !== 1 ? "s" : ""} &middot; {totalReclaimable} MOR to reclaim
            </span>
          </div>
        </div>
      </CardHeader>
      <CardContent className="py-0">
        <div className="space-y-0">
          <div className="flex flex-wrap items-center justify-between gap-3 p-4 rounded-lg bg-amber-500/10 border border-amber-500/25 my-3">
            <div>
              <div className={`${MOR_COLORS.reclaimable} font-semibold`}>
                {totalReclaimable} MOR Ready to Reclaim
              </div>
              <div className="text-xs text-stone-400 mt-0.5">
                {expiredSessions.length} expired session
                {expiredSessions.length !== 1 ? "s" : ""} — settles cleanly with a provider-signed report, then auto-withdraws after the ~24h Morpheus hold.
              </div>
            </div>
            <div className="flex items-center gap-2">
              <AutoReclaimToggle />
              <Button
                onClick={onReclaimAll}
                loading={reclaiming}
                disabled={!hasReclaimable}
              >
                {reclaiming ? "Reclaiming..." : "Reclaim Expired"}
              </Button>
            </div>
          </div>

          <div className="divide-y divide-stone-700">
            {expiredSessions.map((session) => (
              <div
                key={session.sessionId}
                className="py-3 flex items-center gap-3 text-sm"
              >
                <span className="w-2 h-2 rounded-full bg-blue-400 flex-shrink-0" />
                <div className="flex-1 min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="text-stone-300 text-xs truncate">
                      {session.modelName ||
                        session.sessionId.slice(0, 10) + "..."}
                    </span>
                    <span className="font-mono text-stone-600 text-[10px] flex-shrink-0">
                      {session.sessionId.slice(0, 5)}
                    </span>
                    <span className="text-[10px] font-medium text-blue-400/70 border border-blue-400/30 px-1.5 py-0.5 rounded flex-shrink-0">
                      Expired
                    </span>
                  </div>
                  <div className="text-[10px] text-stone-500 mt-0.5">
                    <span className={`${MOR_COLORS.reclaimable} font-medium`}>
                      {session.stakeMor} MOR
                    </span>
                    <span className="mx-1">&middot;</span>
                    {session.expiredHoursAgo}h ago
                  </div>
                </div>
                <button
                  onClick={() => onCloseExpired(session.sessionId)}
                  className="text-stone-500 hover:text-blue-400 text-xs transition-colors"
                >
                  Close
                </button>
              </div>
            ))}
          </div>
        </div>
      </CardContent>
    </Card>
  );
}

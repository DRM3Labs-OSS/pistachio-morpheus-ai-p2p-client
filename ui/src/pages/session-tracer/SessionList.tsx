import { Card, CardContent, CardHeader } from "../../components/Card";
import { timeAgo, timeLeft } from "./helpers";
import type { ProtocolEvent, SessionGroup } from "./types";

interface SessionListProps {
  sessionGroups: SessionGroup[];
  protocolLogs: ProtocolEvent[];
  selectedSession: string | null;
  setSelectedSession: (id: string | null) => void;
  totalSessions: number;
}

export function SessionList({
  sessionGroups,
  protocolLogs,
  selectedSession,
  setSelectedSession,
  totalSessions,
}: SessionListProps) {
  return (
    <Card>
      <CardHeader
        title={`Sessions (${totalSessions})`}
        subtitle="Click to filter protocol events"
      />
      <CardContent className="space-y-1 max-h-[60vh] overflow-y-auto">
        {/* All sessions button */}
        <button
          onClick={() => setSelectedSession(null)}
          className={`w-full text-left px-3 py-2 text-xs font-mono border transition-colors ${
            !selectedSession
              ? "bg-green-900/20 border-green-500/50 text-green-400"
              : "border-stone-700 hover:border-stone-600 text-stone-400"
          }`}
        >
          ALL SESSIONS
        </button>

        {sessionGroups.map((group) => (
          <div key={group.modelId} className="space-y-0.5">
            {/* Model header */}
            <div className="px-3 py-1.5 text-[10px] text-stone-500 tracking-widest uppercase border-b border-stone-800 mt-2 truncate">
              {group.model}, {group.sessions} lanes, {group.totalStakeMor} MOR
            </div>

            {/* Individual sessions */}
            {group.sessionDetails?.map((detail) => {
              const isSelected = selectedSession === detail.sessionId;
              const isExpired = detail.expiresAt < Date.now() / 1000;
              const matchingErrors = protocolLogs.filter(
                (l) =>
                  l.level === "error" &&
                  l.data?.session &&
                  detail.sessionId.startsWith(l.data.session),
              ).length;

              return (
                <button
                  key={detail.sessionId}
                  onClick={() =>
                    setSelectedSession(isSelected ? null : detail.sessionId)
                  }
                  className={`w-full text-left px-3 py-2 border transition-colors ${
                    isSelected
                      ? "bg-green-900/20 border-green-500/50"
                      : "border-stone-800 hover:border-stone-700"
                  }`}
                >
                  <div className="flex items-center justify-between">
                    <span
                      className={`font-mono text-xs ${isExpired ? "text-stone-600" : "text-stone-300"}`}
                    >
                      {detail.sessionId.slice(0, 10)}...
                      {detail.sessionId.slice(-4)}
                    </span>
                    <div className="flex items-center gap-2">
                      {matchingErrors > 0 && (
                        <span className="text-[10px] text-red-400 font-mono">
                          {matchingErrors} err
                        </span>
                      )}
                      <span
                        className={`text-[10px] font-mono ${isExpired ? "text-red-400" : "text-green-400"}`}
                      >
                        {isExpired ? "EXPIRED" : timeLeft(detail.expiresAt)}
                      </span>
                    </div>
                  </div>
                  <div className="flex items-center justify-between mt-1">
                    <span className="text-[10px] text-stone-600">
                      {detail.stakeMor} MOR
                    </span>
                    <div className="flex items-center gap-2">
                      {(detail.tcpCalls ?? 0) > 0 && (
                        <span className="text-[10px] text-cyan-400/60 font-mono">
                          {detail.tcpCalls} tcp
                        </span>
                      )}
                      {(detail.tcpErrors ?? 0) > 0 && (
                        <span className="text-[10px] text-red-400/60 font-mono">
                          {detail.tcpErrors} fail
                        </span>
                      )}
                      <span className="text-[10px] text-stone-600">
                        {timeAgo(detail.openedAt)}
                      </span>
                    </div>
                  </div>
                </button>
              );
            })}
          </div>
        ))}

        {sessionGroups.length === 0 && (
          <div className="text-center py-8 text-stone-600 text-sm">
            No active sessions
          </div>
        )}
      </CardContent>
    </Card>
  );
}

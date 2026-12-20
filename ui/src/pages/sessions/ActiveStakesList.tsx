import { useState, useCallback } from "react";
import { Card, CardContent, CardHeader } from "../../components/Card";
import { ConfirmModal } from "../../components/ConfirmModal";
import type { SessionInfo } from "../../types";
import { StakeRow } from "./StakeRow";

interface ActiveStakesListProps {
  sessions: SessionInfo[];
  totalSessions: number;
  resolveModelName: (modelId: string) => string;
  formatExpiry: (expiresAt: number) => string;
  onClose: (sessionId: string) => void;
  closingSessionId: string | null;
  /** Per-session-id record of the last error seen for this row. Keyed by
   *  individual blockchain session id so a group can show which of its N
   *  sessions had a problem. Rendered in the expanded section with a
   *  Copy Debug JSON button and a dismiss-X. */
  sessionErrors?: Record<
    string,
    { message: string; action: string; at: number }
  >;
  onDismissError?: (sessionId: string) => void;
}

export function ActiveStakesList({
  sessions,
  totalSessions,
  resolveModelName,
  formatExpiry,
  onClose,
  closingSessionId,
  sessionErrors = {},
  onDismissError,
}: ActiveStakesListProps) {
  const [expandedSession, setExpandedSession] = useState<string | null>(null);
  const [pendingConfirm, setPendingConfirm] = useState<{
    title: string;
    message: string;
    action: () => void | Promise<void>;
  } | null>(null);
  const askConfirm = useCallback(
    (title: string, message: string, action: () => void | Promise<void>) => {
      setPendingConfirm({ title, message, action });
    },
    [],
  );

  return (
    <Card>
      <CardHeader
        title="Your Stakes"
        subtitle={
          totalSessions === 0
            ? "No active stakes"
            : `${totalSessions} session${totalSessions !== 1 ? "s" : ""} across ${sessions.length} model${sessions.length !== 1 ? "s" : ""}`
        }
      />
      <CardContent className="p-0">
        {sessions.length === 0 ? (
          <div className="text-center py-12 text-stone-500">
            <svg
              className="w-12 h-12 mx-auto mb-4 text-stone-600"
              fill="none"
              stroke="currentColor"
              viewBox="0 0 24 24"
            >
              <path
                strokeLinecap="round"
                strokeLinejoin="round"
                strokeWidth={1.5}
                d="M19 11H5m14 0a2 2 0 012 2v6a2 2 0 01-2 2H5a2 2 0 01-2-2v-6a2 2 0 012-2m14 0V9a2 2 0 00-2-2M5 11V9a2 2 0 012-2m0 0V5a2 2 0 012-2h6a2 2 0 012 2v2M7 7h10"
              />
            </svg>
            <p className="font-medium">No active stakes</p>
            <p className="text-sm mt-1">
              Open a session above to start using staked inference
            </p>
          </div>
        ) : (
          <div className="divide-y divide-stone-700">
            {sessions.map((session) => (
              <StakeRow
                key={session.id}
                session={session}
                isExpanded={expandedSession === session.id}
                onToggle={() =>
                  setExpandedSession(
                    expandedSession === session.id ? null : session.id,
                  )
                }
                resolveModelName={resolveModelName}
                formatExpiry={formatExpiry}
                onClose={onClose}
                closingSessionId={closingSessionId}
                sessionErrors={sessionErrors}
                onDismissError={onDismissError}
                askConfirm={askConfirm}
              />
            ))}
          </div>
        )}
      </CardContent>
      <ConfirmModal
        open={pendingConfirm !== null}
        title={pendingConfirm?.title ?? ""}
        message={pendingConfirm?.message ?? ""}
        confirmLabel="Close anyway"
        danger
        onConfirm={async () => {
          await pendingConfirm?.action();
          setPendingConfirm(null);
        }}
        onCancel={() => setPendingConfirm(null)}
      />
    </Card>
  );
}

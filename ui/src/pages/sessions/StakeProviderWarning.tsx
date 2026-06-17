/**
 * StakeProviderWarning — the orange "provider offline / no endpoint" callout
 * shown inside an expanded stake row, with a force-close action that starts
 * the 24h hold so the user can recover their MOR.
 */
import type { SessionInfo } from "../../types";

interface StakeProviderWarningProps {
  session: SessionInfo;
  onClose: (sessionId: string) => void;
  askConfirm: (
    title: string,
    message: string,
    action: () => void | Promise<void>,
  ) => void;
}

export function StakeProviderWarning({
  session,
  onClose,
  askConfirm,
}: StakeProviderWarningProps) {
  if (!(session.providerBlocked || !session.providerEndpoint)) return null;
  return (
    <div className="bg-orange-900/30 border border-orange-500/50 p-3 text-sm">
      <div className="flex items-start gap-2">
        <span className="text-lg">⚠️</span>
        <div>
          <p className="text-orange-300 font-medium">
            {!session.providerEndpoint
              ? "No Provider Endpoint"
              : "Provider Offline"}
          </p>
          <p className="text-orange-400/80 text-xs mt-1">
            {!session.providerEndpoint
              ? "This provider has no endpoint registered. Your MOR is staked but unusable. Force close to start the 24h hold and get your MOR back."
              : "This provider is not responding. Force close to start the 24h hold and get your MOR back."}
          </p>
          <button
            onClick={() =>
              askConfirm(
                "Force Close Sessions",
                `Force close all ${session.model} sessions? Closing early puts your MOR on hold for ~24 hours. Consider letting them expire naturally.`,
                async () => {
                  for (const d of (session.sessionDetails || []) as any[]) {
                    await onClose(d.sessionId);
                  }
                },
              )
            }
            className="mt-2 px-3 py-1.5 bg-red-500/20 text-red-400 border border-red-500/40 text-xs font-bold hover:bg-red-500/30 transition-colors"
          >
            Force Close (24h hold)
          </button>
        </div>
      </div>
    </div>
  );
}

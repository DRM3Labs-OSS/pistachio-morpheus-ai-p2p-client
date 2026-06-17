import { Card, CardContent, CardHeader } from "../../components/Card";
import { type ClaimEvent, eventColor, tsStr } from "./types";

export function EventLog({
  events,
  selectedClaim,
}: {
  events: ClaimEvent[];
  selectedClaim: string | null;
}) {
  return (
    <Card>
      <CardHeader
        title={`Claim Events (${events.length}${selectedClaim ? " filtered" : ""})`}
        subtitle={
          selectedClaim
            ? `Claim ${selectedClaim}`
            : "All claims. Click a claim to filter."
        }
      />
      <CardContent className="max-h-[60vh] overflow-y-auto bg-stone-950">
        {events.length === 0 ? (
          <div className="text-center py-16 text-stone-600 text-sm">
            No claim events yet. Use the API to claim a session.
          </div>
        ) : (
          events.map((event) => (
            <div
              key={event.id}
              className="flex items-center gap-2 px-3 py-2 border-b border-stone-900 font-mono text-xs hover:bg-stone-800/30"
            >
              <span className="text-stone-600 w-16 flex-shrink-0">
                {tsStr(event.ts)}
              </span>
              <span
                className={`w-24 flex-shrink-0 font-bold ${
                  eventColor[event.event] || "text-stone-400"
                }`}
              >
                {event.event.toUpperCase()}
              </span>
              <span className="text-stone-500 flex-shrink-0">
                {event.claim_id}
              </span>
              <span className="text-stone-600 truncate flex-1">
                session: {event.session_id.slice(0, 10)}...
              </span>
              <span className="text-stone-600 flex-shrink-0 text-[10px]">
                key: {event.api_key_id.slice(0, 10)}...
              </span>
            </div>
          ))
        )}
      </CardContent>
    </Card>
  );
}

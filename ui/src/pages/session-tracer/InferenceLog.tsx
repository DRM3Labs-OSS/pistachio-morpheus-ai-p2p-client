import { Card, CardContent, CardHeader } from "../../components/Card";
import { formatTs } from "./helpers";
import type { ProtocolEvent } from "./types";

export function InferenceLog({
  inferenceLogs,
}: {
  inferenceLogs: ProtocolEvent[];
}) {
  return (
    <Card className="mt-4">
      <CardHeader
        title={`Inference Log (${inferenceLogs.length})`}
        subtitle="Chat completions: who is using this"
      />
      <CardContent className="max-h-48 overflow-y-auto bg-stone-950">
        {inferenceLogs.length === 0 ? (
          <div className="text-center py-6 text-stone-600 text-sm">
            No inference events yet
          </div>
        ) : (
          inferenceLogs.map((event, i) => (
            <div
              key={i}
              className="flex items-center gap-2 px-3 py-1.5 border-b border-stone-900 font-mono text-xs"
            >
              <span className="text-stone-600 w-20 flex-shrink-0">
                {formatTs(event.timestamp)}
              </span>
              <span
                className={`w-10 flex-shrink-0 font-bold ${event.message.includes("completed") ? "text-green-400" : "text-blue-400"}`}
              >
                {event.message.includes("completed") ? "DONE" : "REQ"}
              </span>
              <span className="text-stone-300 flex-1 truncate">
                {event.message}
              </span>
            </div>
          ))
        )}
      </CardContent>
    </Card>
  );
}

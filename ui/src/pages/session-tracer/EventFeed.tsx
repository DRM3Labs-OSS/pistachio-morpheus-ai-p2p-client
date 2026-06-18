import { Card, CardContent, CardHeader } from "../../components/Card";
import { TcpEventFeed } from "./TcpEventFeed";
import type { TcpLogEntry } from "./TcpEventFeed";
import { ProtocolEventRow } from "./ProtocolEventRow";
import type { ProtocolEvent } from "./types";

interface EventFeedProps {
  viewMode: "protocol" | "tcp";
  setViewMode: (mode: "protocol" | "tcp") => void;
  selectedSession: string | null;
  selectedEvents: ProtocolEvent[];
  selectedTcpEntries: TcpLogEntry[];
  tcpEntries: TcpLogEntry[];
}

export function EventFeed({
  viewMode,
  setViewMode,
  selectedSession,
  selectedEvents,
  selectedTcpEntries,
  tcpEntries,
}: EventFeedProps) {
  return (
    <Card>
      <CardHeader
        title={
          viewMode === "protocol"
            ? `Protocol Events (${selectedEvents.length}${selectedSession ? " filtered" : ""})`
            : `TCP Trace (${selectedTcpEntries.length}${selectedSession ? " filtered" : ""})`
        }
        subtitle={
          selectedSession
            ? `Session ${selectedSession.slice(0, 12)}...`
            : "All sessions. Click a session to filter"
        }
        action={
          <div className="flex gap-1">
            <button
              onClick={() => setViewMode("protocol")}
              className={`px-2 py-1 text-[10px] font-mono border transition-colors ${
                viewMode === "protocol"
                  ? "border-green-500/50 text-green-400 bg-green-900/20"
                  : "border-stone-700 text-stone-500 hover:text-stone-300"
              }`}
            >
              PROTOCOL
            </button>
            <button
              onClick={() => setViewMode("tcp")}
              className={`px-2 py-1 text-[10px] font-mono border transition-colors ${
                viewMode === "tcp"
                  ? "border-cyan-500/50 text-cyan-400 bg-cyan-900/20"
                  : "border-stone-700 text-stone-500 hover:text-stone-300"
              }`}
            >
              TCP ({tcpEntries.length})
            </button>
          </div>
        }
      />
      <CardContent className="max-h-[60vh] overflow-y-auto bg-stone-950">
        {viewMode === "tcp" ? (
          <TcpEventFeed entries={selectedTcpEntries} />
        ) : selectedEvents.length === 0 ? (
          <div className="flex flex-col items-center justify-center py-16 text-stone-600">
            <svg
              width="48"
              height="48"
              viewBox="0 0 24 24"
              fill="none"
              className="mb-4 text-green-500/20"
            >
              <path
                d="M12 2L2 7l10 5 10-5-10-5z"
                stroke="currentColor"
                strokeWidth="1.5"
              />
              <path
                d="M2 17l10 5 10-5"
                stroke="currentColor"
                strokeWidth="1.5"
              />
              <path
                d="M2 12l10 5 10-5"
                stroke="currentColor"
                strokeWidth="1.5"
              />
            </svg>
            <p>No protocol events yet</p>
            <p className="text-xs text-stone-700 mt-1">
              Send a chat request to generate events
            </p>
          </div>
        ) : (
          selectedEvents.map((event, i) => (
            <ProtocolEventRow key={i} event={event} />
          ))
        )}
      </CardContent>
    </Card>
  );
}

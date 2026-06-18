import { PageHeader } from "../../components/PageHeader";
import { SessionTracerIcon } from "../../components/nav/icons";
import { useDataStore } from "../../stores/dataStore";
import { useSessionTracerData } from "./useSessionTracerData";
import { StatsGrid } from "./StatsGrid";
import { SessionList } from "./SessionList";
import { EventFeed } from "./EventFeed";
import { InferenceLog } from "./InferenceLog";

export function SessionTracer() {
  const { loading } = useDataStore();
  const {
    protocolLogs,
    inferenceLogs,
    tcpEntries,
    selectedSession,
    setSelectedSession,
    autoRefresh,
    setAutoRefresh,
    lastRefresh,
    sessionGroups,
    viewMode,
    setViewMode,
    stats,
    selectedEvents,
    selectedTcpEntries,
    copyLogs,
  } = useSessionTracerData();

  if (loading) {
    return (
      <div className="flex items-center justify-center h-64 text-stone-500">
        <div className="text-center">
          <div className="w-8 h-8 border-2 border-green-500/30 border-t-green-500 rounded-full animate-spin mx-auto mb-4" />
          <p>Loading session data...</p>
        </div>
      </div>
    );
  }

  return (
    <div className="space-y-6">
      {/* Header */}
      <PageHeader icon={<SessionTracerIcon />} title="Session Tracer">
        <div className="flex items-center gap-3">
          <button
            onClick={copyLogs}
            className="px-3 py-1.5 text-xs font-mono bg-stone-800 hover:bg-stone-700 text-stone-300 border border-stone-700 transition-colors"
            title="Copy session data + protocol logs as JSON"
          >
            COPY JSON
          </button>
          <button
            onClick={() => setAutoRefresh(!autoRefresh)}
            className={`px-3 py-1.5 text-xs font-mono border transition-colors ${
              autoRefresh
                ? "bg-green-500/10 text-green-400 border-green-500/30"
                : "bg-stone-800 text-stone-500 border-stone-700"
            }`}
          >
            {autoRefresh ? "LIVE" : "PAUSED"}
          </button>
          <span className="text-[10px] text-stone-600 font-mono">
            {lastRefresh.toLocaleTimeString("en-US", { hour12: false })}
          </span>
        </div>
      </PageHeader>

      {/* Stats Grid */}
      <StatsGrid stats={stats} />

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
        {/* Left: Session List */}
        <div className="lg:col-span-1">
          <SessionList
            sessionGroups={sessionGroups}
            protocolLogs={protocolLogs}
            selectedSession={selectedSession}
            setSelectedSession={setSelectedSession}
            totalSessions={stats.totalSessions}
          />
        </div>

        {/* Right: Protocol / TCP Event Feed */}
        <div className="lg:col-span-2">
          <EventFeed
            viewMode={viewMode}
            setViewMode={setViewMode}
            selectedSession={selectedSession}
            selectedEvents={selectedEvents}
            selectedTcpEntries={selectedTcpEntries}
            tcpEntries={tcpEntries}
          />
          <InferenceLog inferenceLogs={inferenceLogs} />
        </div>
      </div>
    </div>
  );
}

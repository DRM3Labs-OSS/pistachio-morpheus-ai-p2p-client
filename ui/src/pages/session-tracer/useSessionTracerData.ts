import { useState, useEffect, useMemo, useCallback } from "react";
import { fetchApi } from "../../api/client";
import type { TcpLogEntry } from "./TcpEventFeed";
import type { ProtocolEvent, SessionGroup, TracerStats } from "./types";

export function useSessionTracerData() {
  const [protocolLogs, setProtocolLogs] = useState<ProtocolEvent[]>([]);
  const [inferenceLogs, setInferenceLogs] = useState<ProtocolEvent[]>([]);
  const [tcpEntries, setTcpEntries] = useState<TcpLogEntry[]>([]);
  const [selectedSession, setSelectedSession] = useState<string | null>(null);
  const [autoRefresh, setAutoRefresh] = useState(true);
  const [lastRefresh, setLastRefresh] = useState<Date>(new Date());
  const [sessionGroups, setSessionGroups] = useState<SessionGroup[]>([]);
  const [viewMode, setViewMode] = useState<"protocol" | "tcp">("protocol");

  // Fetch session details from admin API
  const fetchSessions = useCallback(async () => {
    const result = await fetchApi<{ sessions: SessionGroup[] }>(
      "/api/sessions",
    );
    if (result.ok && result.data) {
      const groups = result.data.sessions.map((g) => ({
        ...g,
        sessionDetails: [...(g.sessionDetails || [])].sort(
          (a, b) => b.openedAt - a.openedAt,
        ),
      }));
      groups.sort((a, b) => {
        const aLatest = a.sessionDetails?.[0]?.openedAt ?? 0;
        const bLatest = b.sessionDetails?.[0]?.openedAt ?? 0;
        return bLatest - aLatest;
      });
      setSessionGroups(groups);
    }
  }, []);

  // Fetch protocol + inference + TCP logs
  const fetchLogs = useCallback(async () => {
    const [proto, infer, tcp] = await Promise.all([
      fetchApi<{ logs: ProtocolEvent[]; count: number }>(
        "/api/logs?category=protocol",
      ),
      fetchApi<{ logs: ProtocolEvent[]; count: number }>(
        "/api/logs?category=inference",
      ),
      fetchApi<{ entries: TcpLogEntry[]; total: number }>(
        "/api/tcp/log?limit=200",
      ),
    ]);
    if (proto.ok && proto.data) setProtocolLogs(proto.data.logs);
    if (infer.ok && infer.data) setInferenceLogs(infer.data.logs);
    if (tcp.ok && tcp.data) setTcpEntries(tcp.data.entries || []);
    setLastRefresh(new Date());
  }, []);

  // Initial + auto-refresh
  useEffect(() => {
    fetchSessions();
    fetchLogs();
    if (!autoRefresh) return;
    const interval = setInterval(() => {
      fetchSessions();
      fetchLogs();
    }, 5000);
    return () => clearInterval(interval);
  }, [autoRefresh, fetchSessions, fetchLogs]);

  // Stats computed from logs
  const stats = useMemo<TracerStats>(() => {
    const initEvents = protocolLogs.filter(
      (l) => l.data?.method === "session.request",
    );
    const promptEvents = protocolLogs.filter(
      (l) => l.data?.method === "session.prompt",
    );
    const errors = protocolLogs.filter((l) => l.level === "error");
    const successes = inferenceLogs.filter((l) =>
      l.message.includes("completed"),
    );
    const avgInitMs =
      initEvents
        .filter((l) => l.data?.latency_ms)
        .reduce((sum, l) => sum + (l.data?.latency_ms || 0), 0) /
      (initEvents.filter((l) => l.data?.latency_ms).length || 1);

    return {
      totalSessions: sessionGroups.reduce((s, g) => s + g.sessions, 0),
      totalStake: sessionGroups.reduce(
        (s, g) => s + parseFloat(g.totalStakeMor),
        0,
      ),
      initCount: initEvents.length,
      promptCount: promptEvents.length,
      errorCount: errors.length,
      successCount: successes.length,
      avgInitMs: Math.round(avgInitMs),
      successRate:
        successes.length + errors.length > 0
          ? Math.round(
              (successes.length / (successes.length + errors.length)) * 100,
            )
          : 100,
    };
  }, [protocolLogs, inferenceLogs, sessionGroups]);

  // Events for selected session
  const selectedEvents = useMemo(() => {
    if (!selectedSession) return protocolLogs;
    return protocolLogs.filter(
      (l) => l.data?.session && selectedSession.startsWith(l.data.session),
    );
  }, [selectedSession, protocolLogs]);

  // TCP entries for selected session
  const selectedTcpEntries = useMemo(() => {
    if (!selectedSession) return tcpEntries;
    const sid = selectedSession.toLowerCase();
    return tcpEntries.filter((e) => e.session_id?.toLowerCase().includes(sid));
  }, [selectedSession, tcpEntries]);

  // Copy logs as JSON
  const copyLogs = useCallback(() => {
    const data = {
      exported: new Date().toISOString(),
      sessions: sessionGroups,
      protocol_events: selectedSession ? selectedEvents : protocolLogs,
      inference_events: inferenceLogs,
      stats,
    };
    navigator.clipboard.writeText(JSON.stringify(data, null, 2));
  }, [
    sessionGroups,
    selectedEvents,
    protocolLogs,
    inferenceLogs,
    selectedSession,
    stats,
  ]);

  return {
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
  };
}

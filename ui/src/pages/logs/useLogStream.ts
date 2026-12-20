import { useState, useEffect, useRef, useCallback } from "react";
import { useSearchParams } from "react-router-dom";
import {
  logsApi,
  fetchApi,
  type LogEntry,
  type LogLevel,
  type LogCategory,
} from "../../api/client";

// Owns the log feed: trace-mode REST fetch, WebSocket subscription, recent
// backfill, filters, expansion, and derived stats. Pure structural extraction
// from Logs.tsx — behavior unchanged.
export function useLogStream() {
  const [searchParams, setSearchParams] = useSearchParams();
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [connected, setConnected] = useState(false);
  const [autoScroll, setAutoScroll] = useState(true);
  const [expandedIds, setExpandedIds] = useState<Set<string>>(new Set());
  const [levelFilter, setLevelFilter] = useState<LogLevel | "all">(
    (searchParams.get("level") as LogLevel) || "all",
  );
  const [categoryFilter, setCategoryFilter] = useState<LogCategory | "all">(
    (searchParams.get("category") as LogCategory) || "all",
  );
  const [searchQuery, setSearchQuery] = useState(
    searchParams.get("trace") || searchParams.get("q") || "",
  );
  const [paused, setPaused] = useState(false);
  const [traceMode, setTraceMode] = useState<string | null>(
    searchParams.get("trace"),
  );
  const logContainerRef = useRef<HTMLDivElement>(null);
  const wsRef = useRef<WebSocket | null>(null);

  // If ?trace= is in URL, fetch those logs from REST API immediately
  useEffect(() => {
    const traceId = searchParams.get("trace");
    if (traceId) {
      setTraceMode(traceId);
      setSearchQuery(traceId);
      fetchApi<{ logs: LogEntry[]; count: number }>(
        `/api/logs/trace/${traceId}`,
      ).then((result) => {
        if (result.ok && result.data) {
          setLogs(
            result.data.logs.map((e, i) => ({
              ...e,
              id: e.id || `trace-${i}`,
            })),
          );
        }
      });
    }
  }, [searchParams]);

  // Connect to WebSocket (skip if in trace mode — we already have the data)
  useEffect(() => {
    if (traceMode) return; // Trace mode uses REST, not WebSocket

    const connect = () => {
      let logCounter = 0;
      wsRef.current = logsApi.subscribe(
        (entry) => {
          if (!paused) {
            if (!entry.id) entry.id = `log-${Date.now()}-${logCounter++}`;
            setLogs((prev) => [...prev.slice(-4999), entry]); // Keep last 5000
          }
        },
        () => {
          setConnected(false);
          setTimeout(connect, 3000);
        },
        () => {
          setConnected(false);
        },
      );

      wsRef.current.onopen = () => {
        setConnected(true);
      };
    };

    // Load recent logs first
    logsApi.getRecent().then((result) => {
      if (result.ok && result.data) {
        setLogs(result.data.map((e, i) => ({ ...e, id: e.id || `init-${i}` })));
      }
    });

    connect();

    return () => {
      wsRef.current?.close();
    };
  }, [paused, traceMode]);

  // Auto-scroll
  useEffect(() => {
    if (autoScroll && logContainerRef.current) {
      logContainerRef.current.scrollTop = logContainerRef.current.scrollHeight;
    }
  }, [logs, autoScroll]);

  const toggleExpanded = useCallback((id: string) => {
    setExpandedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) {
        next.delete(id);
      } else {
        next.add(id);
        setAutoScroll(false);
      }
      return next;
    });
  }, []);

  const clearLogs = useCallback(() => {
    setLogs([]);
  }, []);

  // Jump into trace mode for a given trace id (from a row click).
  const enterTrace = useCallback(
    (traceId: string) => {
      setSearchQuery(traceId);
      setSearchParams({ trace: traceId });
      setTraceMode(traceId);
      fetchApi<{ logs: LogEntry[]; count: number }>(
        `/api/logs/trace/${traceId}`,
      ).then((result) => {
        if (result.ok && result.data) {
          setLogs(
            result.data.logs.map((e, i) => ({
              ...e,
              id: e.id || `trace-${i}`,
            })),
          );
        }
      });
    },
    [setSearchParams],
  );

  // Clear any active trace + search and reset URL.
  const clearTrace = useCallback(() => {
    setTraceMode(null);
    setSearchQuery("");
    setSearchParams({});
  }, [setSearchParams]);

  // Filter logs
  const filteredLogs = logs.filter((log) => {
    if (levelFilter !== "all" && log.level !== levelFilter) return false;
    if (categoryFilter !== "all" && log.category !== categoryFilter)
      return false;
    if (searchQuery) {
      const q = searchQuery.toLowerCase();
      const matchMsg = (log.message || "").toLowerCase().includes(q);
      const matchTrace = (log.trace_id || "").toLowerCase().includes(q);
      const matchData = JSON.stringify(log.data || "")
        .toLowerCase()
        .includes(q);
      if (!matchMsg && !matchTrace && !matchData) return false;
    }
    return true;
  });

  // Stats
  const stats = {
    total: logs.length,
    error: logs.filter((l) => l.level === "error").length,
    warn: logs.filter((l) => l.level === "warn").length,
    info: logs.filter((l) => l.level === "info").length,
  };

  return {
    logs,
    filteredLogs,
    stats,
    connected,
    autoScroll,
    setAutoScroll,
    expandedIds,
    toggleExpanded,
    levelFilter,
    setLevelFilter,
    categoryFilter,
    setCategoryFilter,
    searchQuery,
    setSearchQuery,
    paused,
    setPaused,
    traceMode,
    setSearchParams,
    setTraceMode,
    clearLogs,
    enterTrace,
    clearTrace,
    logContainerRef,
  };
}

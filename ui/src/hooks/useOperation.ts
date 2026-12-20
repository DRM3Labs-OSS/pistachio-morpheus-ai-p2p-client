/**
 * useOperation
 *
 * Drives a running operation from the UI side:
 *   - polls GET /admin/api/operations/:id every 1.5s while Running
 *   - subscribes to /admin/ws/logs and keeps every entry whose trace_id
 *     matches the operationId (tail buffer of last MAX_LOGS rows)
 *   - exposes a single `{operation, logs, error}` object for the modal
 *
 * The hook is defensive about the two known failure modes: operation_id
 * not found (server restarted mid-op) and WebSocket drop. Polling stops
 * once the operation reaches a terminal status.
 */

import { useEffect, useRef, useState } from "react";
import { operationsApi, type Operation } from "../api/client/operations";
import { logsApi, type LogEntry } from "../api/client/logs";

const POLL_INTERVAL_MS = 1500;
const LOG_RECONNECT_MS = 3000;
const MAX_LOGS = 500;

export interface UseOperationResult {
  operation: Operation | null;
  logs: LogEntry[];
  error: string | null;
}

export function useOperation(operationId: string | null): UseOperationResult {
  const [operation, setOperation] = useState<Operation | null>(null);
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [error, setError] = useState<string | null>(null);

  // Latest operation status kept in a ref so the polling loop can decide
  // whether to stop without retriggering the effect.
  const statusRef = useRef<Operation["status"] | null>(null);

  useEffect(() => {
    if (!operationId) {
      setOperation(null);
      setLogs([]);
      setError(null);
      statusRef.current = null;
      return;
    }

    let cancelled = false;
    let pollTimer: ReturnType<typeof setTimeout> | null = null;
    let socket: WebSocket | null = null;
    let reconnectTimer: ReturnType<typeof setTimeout> | null = null;

    const fetchOnce = async () => {
      const res = await operationsApi.get(operationId);
      if (cancelled) return;
      if (res.ok && res.data) {
        setOperation(res.data);
        statusRef.current = res.data.status;
        if (res.data.status !== "running") {
          // One final refresh, then stop polling. Leaves the log socket open
          // for a moment in case a trailing log line arrives after status=done.
          return false;
        }
        return true;
      }
      setError(res.error || "Failed to read operation status");
      return false;
    };

    const poll = async () => {
      const keepGoing = await fetchOnce();
      if (cancelled) return;
      if (keepGoing) {
        pollTimer = setTimeout(poll, POLL_INTERVAL_MS);
      }
    };

    // Fetch recent logs first so the modal is not empty for the first second.
    (async () => {
      const recent = await logsApi.getByTrace(operationId);
      if (cancelled) return;
      if (recent.ok && recent.data) {
        setLogs(recent.data.slice(-MAX_LOGS));
      }
    })();

    const connectSocket = () => {
      if (cancelled) return;
      socket = logsApi.subscribe(
        (entry) => {
          if (entry.trace_id !== operationId) return;
          setLogs((prev) => {
            const next = [...prev, entry];
            return next.length > MAX_LOGS ? next.slice(-MAX_LOGS) : next;
          });
        },
        undefined,
        () => {
          if (cancelled) return;
          // Reconnect only while the op is still running; no point after Done.
          if (statusRef.current === "running" || statusRef.current === null) {
            reconnectTimer = setTimeout(connectSocket, LOG_RECONNECT_MS);
          }
        },
      );
    };

    poll();
    connectSocket();

    return () => {
      cancelled = true;
      if (pollTimer) clearTimeout(pollTimer);
      if (reconnectTimer) clearTimeout(reconnectTimer);
      if (socket) {
        try {
          socket.close();
        } catch {
          /* noop */
        }
      }
    };
  }, [operationId]);

  return { operation, logs, error };
}

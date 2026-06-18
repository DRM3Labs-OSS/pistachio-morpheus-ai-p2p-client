interface TcpLogEntry {
  ts: number;
  method: string;
  endpoint: string;
  session_id?: string;
  bid_id?: string;
  model_id?: string;
  connect_ms: number;
  write_ms: number;
  read_ms: number;
  total_ms: number;
  request_bytes: number;
  response_bytes: number;
  request_head?: string;
  response_head?: string;
  ok: boolean;
  response_type: string;
  error?: string;
  error_class?: string;
}

export type { TcpLogEntry };

export function TcpEventFeed({ entries }: { entries: TcpLogEntry[] }) {
  if (entries.length === 0) {
    return (
      <div className="text-center py-16 text-stone-600 text-sm">
        No TCP events yet
      </div>
    );
  }

  return (
    <>
      {entries.map((entry, i) => {
        const tsDate = new Date(entry.ts);
        const tsStr =
          tsDate.toLocaleTimeString("en-US", {
            hour12: false,
            hour: "2-digit",
            minute: "2-digit",
            second: "2-digit",
          }) +
          "." +
          String(tsDate.getMilliseconds()).padStart(3, "0");
        return (
          <div
            key={i}
            className={`border-b border-stone-900 px-3 py-2 hover:bg-stone-800/50 transition-colors ${
              !entry.ok ? "bg-red-950/20" : ""
            }`}
          >
            <div className="flex items-center gap-2 font-mono text-xs">
              <span className="text-stone-600 w-20 flex-shrink-0">{tsStr}</span>
              <span
                className={`px-1.5 py-0.5 border text-[10px] ${
                  entry.method === "session.request"
                    ? "text-violet-400 border-violet-800"
                    : entry.method === "session.prompt"
                      ? "text-green-400 border-green-800"
                      : entry.method === "session.report"
                        ? "text-blue-400 border-blue-800"
                        : "text-stone-400 border-stone-700"
                }`}
              >
                {entry.method}
              </span>
              <span
                className={`text-[10px] px-1 ${
                  entry.ok ? "text-green-400" : "text-red-400"
                }`}
              >
                {entry.ok ? entry.response_type : entry.error_class || "error"}
              </span>
              <span className="text-stone-500 flex-1 truncate text-[10px]">
                {entry.endpoint}
              </span>
              <span className="text-cyan-400 text-[10px] flex-shrink-0">
                {entry.total_ms}ms
              </span>
            </div>
            <div className="flex items-center gap-3 mt-1 pl-[88px] text-[10px]">
              <span className="text-stone-600">
                connect{" "}
                <span className="text-stone-400">{entry.connect_ms}ms</span>
              </span>
              <span className="text-stone-600">
                write <span className="text-stone-400">{entry.write_ms}ms</span>
              </span>
              <span className="text-stone-600">
                read <span className="text-stone-400">{entry.read_ms}ms</span>
              </span>
              <span className="text-stone-600">
                req{" "}
                <span className="text-stone-400">{entry.request_bytes}B</span>
              </span>
              <span className="text-stone-600">
                res{" "}
                <span className="text-stone-400">{entry.response_bytes}B</span>
              </span>
              {entry.error && (
                <span className="text-red-400 truncate max-w-xs">
                  {entry.error}
                </span>
              )}
            </div>
          </div>
        );
      })}
    </>
  );
}

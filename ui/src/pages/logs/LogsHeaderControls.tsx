// Right-hand controls in the Activity Log page header: copy-curl button,
// the active-trace banner, and the live/polling connection indicator.
export function LogsHeaderControls({
  connected,
  traceMode,
  onClearTrace,
}: {
  connected: boolean;
  traceMode: string | null;
  onClearTrace: () => void;
}) {
  return (
    <div className="flex items-center gap-4 flex-shrink-0">
      <button
        onClick={() => {
          const base = window.location.origin;
          const cmd = `curl -N ${base}/admin/api/logs/stream`;
          navigator.clipboard.writeText(cmd);
          const el = document.getElementById("copyHint");
          if (el) {
            el.textContent = "Copied!";
            setTimeout(() => {
              el.textContent = "click to copy";
            }, 1500);
          }
        }}
        className="hidden sm:flex items-center gap-3 bg-stone-800/60 hover:bg-stone-700/60 border border-stone-700 hover:border-green-500/40 rounded-lg px-4 py-2 transition-all group"
        title="Copy curl command to stream logs in your terminal"
      >
        <svg
          className="w-4 h-4 text-green-500 flex-shrink-0"
          fill="none"
          stroke="currentColor"
          viewBox="0 0 24 24"
        >
          <path
            strokeLinecap="round"
            strokeLinejoin="round"
            strokeWidth={2}
            d="M8 9l3 3-3 3m5 0h3M5 20h14a2 2 0 002-2V6a2 2 0 00-2-2H5a2 2 0 00-2 2v12a2 2 0 002 2z"
          />
        </svg>
        <div className="text-left">
          <div className="text-xs text-stone-300 font-mono group-hover:text-green-300 transition-colors">
            curl -N /admin/api/logs/stream
          </div>
          <div className="text-[10px] text-stone-500" id="copyHint">
            Click to copy. Paste in terminal for live tail.
          </div>
        </div>
      </button>
      {traceMode && (
        <button
          onClick={onClearTrace}
          className="text-amber-400 hover:text-amber-300 text-xs border border-amber-500/30 px-2 py-1 rounded transition-colors"
        >
          Viewing trace {traceMode.slice(0, 8)}... Click to clear
        </button>
      )}
      <div className="flex items-center gap-2">
        {connected ? (
          <>
            <div className="w-3 h-3 rounded-full bg-green-500 animate-pulse" />
            <span className="text-green-400">Live</span>
          </>
        ) : (
          <>
            <div className="w-3 h-3 rounded-full bg-stone-500" />
            <span className="text-stone-400">Polling</span>
          </>
        )}
      </div>
    </div>
  );
}

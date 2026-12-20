// Placeholder shown in the log viewer when there are no (filtered) logs.
export function LogsEmptyState() {
  return (
    <div className="flex flex-col items-center justify-center h-full text-stone-500">
      {/* Terminal/monitor SVG with pulse effect */}
      <svg
        width="80"
        height="80"
        viewBox="0 0 24 24"
        fill="none"
        className="mb-4 text-blue-500/30"
      >
        {/* Monitor frame */}
        <rect
          x="2"
          y="3"
          width="20"
          height="14"
          rx="2"
          stroke="currentColor"
          strokeWidth="1.5"
          className="text-blue-500/40"
        />
        {/* Screen */}
        <rect
          x="4"
          y="5"
          width="16"
          height="10"
          rx="1"
          fill="currentColor"
          className="text-blue-500/10"
        />
        {/* Blinking cursor line */}
        <rect
          x="6"
          y="8"
          width="8"
          height="1.5"
          rx="0.5"
          fill="currentColor"
          className="text-blue-500/60 animate-pulse"
        />
        <rect
          x="6"
          y="11"
          width="5"
          height="1.5"
          rx="0.5"
          fill="currentColor"
          className="text-blue-500/40"
        />
        {/* Stand */}
        <path
          d="M8 17h8l-1 3H9l-1-3z"
          stroke="currentColor"
          strokeWidth="1.5"
          className="text-blue-500/40"
        />
        {/* Base */}
        <rect
          x="7"
          y="20"
          width="10"
          height="1"
          rx="0.5"
          fill="currentColor"
          className="text-blue-500/40"
        />
      </svg>
      <p className="text-stone-400">No logs yet</p>
      <p className="text-sm text-stone-600">Waiting for system activity...</p>
    </div>
  );
}

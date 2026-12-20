import { Card, CardContent } from "../../components/Card";
import { Dropdown } from "../../components/Dropdown";
import type { LogEntry, LogLevel, LogCategory } from "../../api/client";
import { PinIcon } from "./constants";
import { LogDimensionPills } from "./LogDimensionPills";

const levelOptions = [
  { value: "all", label: "All Levels" },
  { value: "error", label: "Error" },
  { value: "warn", label: "Warning" },
  { value: "info", label: "Info" },
  { value: "debug", label: "Debug" },
  { value: "trace", label: "Trace" },
];

const categoryOptions = [
  { value: "all", label: "All Categories" },
  { value: "inference", label: "Inference" },
  { value: "protocol", label: "Protocol" },
  { value: "session", label: "Sessions" },
  { value: "provider", label: "Provider" },
  { value: "plan", label: "Staker" },
  { value: "system", label: "System" },
  { value: "api", label: "API" },
];

export function LogsFilters({
  logs,
  searchQuery,
  onSearchChange,
  onPillToggle,
  categoryFilter,
  setCategoryFilter,
  levelFilter,
  setLevelFilter,
  paused,
  setPaused,
  autoScroll,
  setAutoScroll,
  clearLogs,
}: {
  logs: LogEntry[];
  searchQuery: string;
  onSearchChange: (value: string) => void;
  onPillToggle: (value: string) => void;
  categoryFilter: LogCategory | "all";
  setCategoryFilter: (v: LogCategory | "all") => void;
  levelFilter: LogLevel | "all";
  setLevelFilter: (v: LogLevel | "all") => void;
  paused: boolean;
  setPaused: (v: boolean) => void;
  autoScroll: boolean;
  setAutoScroll: (v: boolean) => void;
  clearLogs: () => void;
}) {
  return (
    <Card>
      <CardContent className="py-3 space-y-2">
        <div className="flex flex-wrap items-center gap-2 sm:gap-4">
          {/* Search */}
          <div className="flex-1 min-w-[140px] sm:min-w-[200px]">
            <input
              type="text"
              placeholder="Search logs, trace IDs, models, sessions..."
              value={searchQuery}
              onChange={(e) => onSearchChange(e.target.value)}
              className="w-full px-3 py-1.5 bg-stone-800 border border-stone-700 rounded text-white placeholder-stone-500 text-sm focus:outline-none focus:border-blue-500"
            />
          </div>

          {/* Category filter */}
          <div className="w-28 sm:w-36">
            <Dropdown
              value={categoryFilter}
              onChange={(v) => setCategoryFilter(v as LogCategory | "all")}
              options={categoryOptions}
              placeholder="Category"
            />
          </div>

          {/* Level filter */}
          <div className="w-28 sm:w-36">
            <Dropdown
              value={levelFilter}
              onChange={(v) => setLevelFilter(v as LogLevel | "all")}
              options={levelOptions}
              placeholder="Level"
            />
          </div>

          {/* Controls */}
          <div className="flex items-center gap-2">
            <button
              onClick={() => setPaused(!paused)}
              className={`px-2 sm:px-3 py-1.5 rounded text-sm font-medium transition-colors flex items-center gap-1 sm:gap-2 ${
                paused
                  ? "bg-amber-500/20 text-amber-400 border border-amber-500/30"
                  : "bg-green-500/20 text-green-400 border border-green-500/30"
              }`}
            >
              {paused ? "▶" : "⏸"}
              <span className="hidden sm:inline">
                {paused ? "Resume" : "Pause"}
              </span>
            </button>

            <button
              onClick={() => setAutoScroll(!autoScroll)}
              className={`px-2 sm:px-3 py-1.5 rounded text-sm font-medium transition-colors flex items-center gap-1 sm:gap-2 ${
                autoScroll
                  ? "bg-blue-500/20 text-blue-400 border border-blue-500/30"
                  : "bg-stone-700 text-stone-400"
              }`}
              title={autoScroll ? "Pinned to bottom" : "Manual scroll"}
            >
              <PinIcon pinned={autoScroll} />
              <span className="hidden sm:inline">
                {autoScroll ? "Pinned" : "Unpinned"}
              </span>
            </button>

            <button
              onClick={clearLogs}
              className="px-2 sm:px-3 py-1.5 bg-stone-700 hover:bg-stone-600 rounded text-sm text-stone-300 transition-colors"
            >
              Clear
            </button>
          </div>
        </div>

        {/* Dimension pills — auto-detected from log data */}
        <LogDimensionPills
          logs={logs}
          searchQuery={searchQuery}
          onToggle={onPillToggle}
        />
      </CardContent>
    </Card>
  );
}

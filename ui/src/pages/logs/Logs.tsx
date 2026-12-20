import { Card, CardHeader } from "../../components/Card";
import { PageHeader } from "../../components/PageHeader";
import { ActivityLogIcon } from "../../components/nav/icons";
import { LogEntryRow } from "./LogEntryRow";
import { useLogStream } from "./useLogStream";
import { LogsHeaderControls } from "./LogsHeaderControls";
import { LogStatsBar } from "./LogStatsBar";
import { LogsFilters } from "./LogsFilters";
import { LogsEmptyState } from "./LogsEmptyState";

export function Logs() {
  const {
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
    clearLogs,
    enterTrace,
    clearTrace,
    logContainerRef,
  } = useLogStream();

  // Typing in search clears trace mode once the box empties.
  const handleSearchChange = (value: string) => {
    setSearchQuery(value);
    if (!value) clearTrace();
  };

  // Toggling a dimension pill: select it, or clear (and drop trace) if already active.
  const handlePillToggle = (value: string) => {
    if (searchQuery === value) {
      setSearchQuery("");
      clearTrace();
    } else {
      setSearchQuery(value);
    }
  };

  return (
    <div className="h-full flex flex-col space-y-4">
      {/* Header */}
      <PageHeader icon={<ActivityLogIcon />} title="Activity Log">
        <LogsHeaderControls
          connected={connected}
          traceMode={traceMode}
          onClearTrace={clearTrace}
        />
      </PageHeader>

      {/* Stats bar - transparent backgrounds, just borders */}
      <LogStatsBar stats={stats} />

      {/* Filters */}
      <LogsFilters
        logs={logs}
        searchQuery={searchQuery}
        onSearchChange={handleSearchChange}
        onPillToggle={handlePillToggle}
        categoryFilter={categoryFilter}
        setCategoryFilter={setCategoryFilter}
        levelFilter={levelFilter}
        setLevelFilter={setLevelFilter}
        paused={paused}
        setPaused={setPaused}
        autoScroll={autoScroll}
        setAutoScroll={setAutoScroll}
        clearLogs={clearLogs}
      />

      {/* Log viewer */}
      <Card className="flex-1 overflow-hidden">
        <CardHeader
          title={`Logs (${filteredLogs.length}${filteredLogs.length !== logs.length ? ` of ${logs.length}` : ""})`}
          subtitle="Click row to expand details"
        />
        <div
          ref={logContainerRef}
          className="h-[calc(100vh-400px)] min-h-[200px] overflow-y-auto bg-stone-950 font-mono"
        >
          {filteredLogs.length === 0 ? (
            <LogsEmptyState />
          ) : (
            filteredLogs.map((entry) => (
              <LogEntryRow
                key={entry.id}
                entry={entry}
                expanded={expandedIds.has(entry.id)}
                onToggle={() => toggleExpanded(entry.id)}
                onTraceClick={enterTrace}
              />
            ))
          )}
        </div>
      </Card>

      {/* Trace modal removed — trace IDs now filter inline via search */}
    </div>
  );
}

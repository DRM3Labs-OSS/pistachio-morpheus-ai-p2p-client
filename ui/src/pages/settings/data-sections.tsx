import { useState, useEffect, useCallback } from "react";
import { CardContent } from "../../components/Card";
import { ConfirmModal } from "../../components/ConfirmModal";
import { fetchApi } from "../../api/client";
import {
  ICON_COLORS,
  SectionCard,
  CollapsibleHeader,
  dbIcon,
  wrenchIcon,
} from "./settings-ui";

interface DbStats {
  path: string;
  sizeBytes: number;
  sizeMb: string;
  tables: { name: string; rows: number }[];
}
interface CleanupAction {
  id: string;
  label: string;
  description: string;
  danger: boolean;
  endpoint: string;
  method: string;
  confirmMessage: string;
}

const CLEANUP_ACTIONS: CleanupAction[] = [
  {
    id: "health",
    label: "Clear Model Health",
    description: "Remove all model health records and traces.",
    danger: false,
    endpoint: "/api/model-health",
    method: "DELETE",
    confirmMessage:
      "Delete all health data? Sessions and staked MOR are not affected.",
  },
  {
    id: "templates-reset",
    label: "Reset Stake Templates",
    description: "Restore stock templates. Custom templates are removed.",
    danger: false,
    endpoint: "/api/templates/reset",
    method: "POST",
    confirmMessage:
      "Reset all stake templates to defaults? Active plan will be stopped.",
  },
  {
    id: "session-cache",
    label: "Rebuild Session Cache",
    description: "Force a fresh chain enumeration. Takes ~30-60s.",
    danger: false,
    endpoint: "/api/database/rebuild-session-cache",
    method: "POST",
    confirmMessage: "Rebuild the session cache from chain?",
  },
  {
    id: "purge",
    label: "Factory Reset Database",
    description: "Delete the entire local database. Server restart required.",
    danger: true,
    endpoint: "/api/database/purge",
    method: "DELETE",
    confirmMessage:
      "This deletes pistachio.db. Restart required. On-chain sessions are NOT affected.",
  },
];

export function LocalDatabase() {
  const [dbStats, setDbStats] = useState<DbStats | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [open, setOpen] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await fetchApi<DbStats>("/api/database/stats", {
        timeout: 5000,
      });
      if (res.ok && res.data) {
        setDbStats(res.data);
      } else {
        setError(res.error || "Failed to load database stats");
      }
    } catch {
      setError("Could not reach the database stats endpoint");
    }
    setLoading(false);
  }, []);

  useEffect(() => {
    load();
  }, [load]);

  const totalRows = dbStats?.tables.reduce((sum, t) => sum + t.rows, 0) ?? 0;

  const subtitle = loading
    ? "Checking..."
    : dbStats
      ? `${dbStats.sizeMb} on disk, ${totalRows.toLocaleString()} rows`
      : error
        ? "Not available"
        : "Not available";

  return (
    <SectionCard>
      <CollapsibleHeader
        title="Local Database"
        subtitle={subtitle}
        icon={dbIcon}
        iconColor={ICON_COLORS.database}
        open={open}
        onToggle={() => setOpen(!open)}
      />
      {open && (
        <CardContent>
          {error && <p className="text-xs text-stone-400 mb-3">{error}</p>}
          {dbStats && (
            <>
              <p className="text-xs text-stone-500 font-mono mb-4">
                {dbStats.path}
              </p>
              <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 gap-2">
                {dbStats.tables.map((t) => (
                  <div
                    key={t.name}
                    className="px-3 py-2 bg-stone-800/50 border border-stone-700/40 rounded"
                  >
                    <div className="text-xs text-stone-500 truncate">
                      {t.name}
                    </div>
                    <div className="text-sm text-stone-300 font-mono">
                      {t.rows.toLocaleString()}
                    </div>
                  </div>
                ))}
              </div>
            </>
          )}
          {loading && !dbStats && (
            <p className="text-xs text-stone-500">Loading...</p>
          )}
        </CardContent>
      )}
    </SectionCard>
  );
}

export function Maintenance() {
  const [running, setRunning] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [confirmAction, setConfirmAction] = useState<CleanupAction | null>(
    null,
  );
  const [open, setOpen] = useState(false);

  const handleAction = async (action: CleanupAction) => {
    setRunning(action.id);
    setConfirmAction(null);
    setMessage(null);
    const res = await fetchApi<{ message?: string }>(action.endpoint, {
      method: action.method,
      timeout: 60000,
    });
    setMessage(
      res.ok
        ? res.data?.message || `${action.label} completed.`
        : `Error: ${res.error}`,
    );
    setRunning(null);
  };

  return (
    <>
      <SectionCard>
        <CollapsibleHeader
          title="Maintenance"
          subtitle="Cache rebuilds, data cleanup, factory reset"
          icon={wrenchIcon}
          iconColor={ICON_COLORS.maintenance}
          open={open}
          onToggle={() => setOpen(!open)}
        />
        {open && (
          <CardContent>
            {message && (
              <div
                className={`mb-4 px-3 py-2 text-sm rounded border ${message.startsWith("Error") ? "text-red-400 border-red-900/50 bg-red-950/30" : "text-green-400 border-green-900/50 bg-green-950/30"}`}
              >
                {message}
              </div>
            )}
            <div className="space-y-3">
              {CLEANUP_ACTIONS.map((action) => (
                <div
                  key={action.id}
                  className="flex items-center justify-between py-2 border-b border-stone-800/50 last:border-0"
                >
                  <div className="flex-1 min-w-0 mr-4">
                    <div className="text-sm text-stone-200 font-medium">
                      {action.label}
                    </div>
                    <div className="text-xs text-stone-500 mt-0.5">
                      {action.description}
                    </div>
                  </div>
                  <button
                    onClick={() => setConfirmAction(action)}
                    disabled={running === action.id}
                    className={`px-3 py-1.5 text-xs font-medium rounded border transition-colors flex-shrink-0 ${action.danger ? "text-red-400 border-red-900/50 hover:bg-red-950/30" : "text-stone-300 border-stone-700 hover:bg-stone-700 hover:text-white"} disabled:opacity-50`}
                  >
                    {running === action.id
                      ? "Running..."
                      : action.danger
                        ? "Reset"
                        : "Run"}
                  </button>
                </div>
              ))}
            </div>
          </CardContent>
        )}
      </SectionCard>
      <ConfirmModal
        open={confirmAction !== null}
        title={confirmAction?.label ?? ""}
        message={confirmAction?.confirmMessage ?? ""}
        confirmLabel={confirmAction?.danger ? "Yes, Reset" : "Run"}
        danger={confirmAction?.danger ?? false}
        onConfirm={() => confirmAction && handleAction(confirmAction)}
        onCancel={() => setConfirmAction(null)}
      />
    </>
  );
}

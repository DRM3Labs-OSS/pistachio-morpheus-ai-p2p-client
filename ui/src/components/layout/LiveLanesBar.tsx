import { useEffect, useRef, useState } from "react";
import { Link } from "react-router-dom";
import { fetchApi } from "../../api/client";
import { buildMorBuckets, formatMor } from "../../lib/morBuckets";
import { useDataStore } from "../../stores/dataStore";
import type { DataState, ExpiredSessionEntry } from "../../stores/dataStore";
import type { SessionInfo, WalletInfo } from "../../types";

export interface PlanBrief {
  state: string;
  planName: string | null;
  targetTotal: number;
  actualTotal: number;
  waitingForMor: boolean;
  nextTickAt: number | null;
}

export interface LiveLanesBarViewProps {
  sessions: SessionInfo[];
  wallet: WalletInfo | null;
  expiredSessions: ExpiredSessionEntry[];
  expiredReclaimableMor: string;
  sessionsHydrated: boolean;
  expiredHydrated: boolean;
  chainAccounting: DataState["chainAccounting"];
  plan: PlanBrief | null;
  defaultExpanded?: boolean;
}

function formatRemaining(expiresAt?: number): string {
  if (!expiresAt) return "—";
  const nowSec = Math.floor(Date.now() / 1000);
  const expSec = expiresAt > 1e12 ? Math.floor(expiresAt / 1000) : expiresAt;
  const diff = expSec - nowSec;
  if (diff <= 0) return "expired";
  if (diff < 60) return `${diff}s`;
  if (diff < 3600) return `${Math.floor(diff / 60)}m`;
  const h = Math.floor(diff / 3600);
  const m = Math.floor((diff % 3600) / 60);
  return m > 0 ? `${h}h ${m}m` : `${h}h`;
}

export function LiveLanesBar() {
  const sessions = useDataStore((s) => s.sessions);
  const wallet = useDataStore((s) => s.wallet);
  const expiredSessions = useDataStore((s) => s.expiredSessions);
  const expiredReclaimableMor = useDataStore((s) => s.expiredReclaimableMor);
  const sessionsHydrated = useDataStore((s) => s.sessionsHydrated);
  const expiredHydrated = useDataStore((s) => s.expiredHydrated);
  const chainAccounting = useDataStore((s) => s.chainAccounting);
  const refresh = useDataStore((s) => s.refresh);

  const [plan, setPlan] = useState<PlanBrief | null>(null);
  const [nowTick, setNowTick] = useState(() => Date.now());

  // Keep lane counts + Auto-Staker state fresh on every page
  useEffect(() => {
    let active = true;

    const pollPlan = async () => {
      try {
        const res = await fetchApi<{
          state?: string;
          plan?: {
            name?: string;
            targets?: Array<{ targetSessions?: number }>;
          } | null;
          modelStatuses?: Array<{
            targetSessions?: number;
            actualSessions?: number;
          }>;
          log?: Array<{ message?: string }>;
          nextTickAt?: number;
        }>("/api/plan");
        if (!active || !res.ok || !res.data) return;
        const d = res.data;
        const statuses = d.modelStatuses || [];
        const targetTotal =
          statuses.length > 0
            ? statuses.reduce((s, m) => s + (m.targetSessions || 0), 0)
            : (d.plan?.targets || []).reduce((s, t) => s + (t.targetSessions || 0), 0);
        const actualTotal = statuses.reduce((s, m) => s + (m.actualSessions || 0), 0);
        const lastMsg = d.log?.length ? d.log[d.log.length - 1]?.message || "" : "";
        setPlan({
          state: d.state || "stopped",
          planName: d.plan?.name || null,
          targetTotal,
          actualTotal,
          waitingForMor:
            d.state === "running" &&
            actualTotal < targetTotal &&
            lastMsg.toLowerCase().includes("waiting for mor"),
          nextTickAt: d.nextTickAt || null,
        });
      } catch {
        // non-fatal
      }
    };

    pollPlan();
    const pollIv = setInterval(() => {
      pollPlan();
      refresh();
    }, 15_000);
    const clockIv = setInterval(() => setNowTick(Date.now()), 30_000);

    return () => {
      active = false;
      clearInterval(pollIv);
      clearInterval(clockIv);
    };
  }, [refresh]);

  void nowTick;

  return (
    <LiveLanesBarView
      sessions={sessions}
      wallet={wallet}
      expiredSessions={expiredSessions}
      expiredReclaimableMor={expiredReclaimableMor}
      sessionsHydrated={sessionsHydrated}
      expiredHydrated={expiredHydrated}
      chainAccounting={chainAccounting}
      plan={plan}
    />
  );
}

export function LiveLanesBarView({
  sessions,
  wallet,
  expiredSessions,
  expiredReclaimableMor,
  sessionsHydrated,
  expiredHydrated,
  chainAccounting,
  plan,
  defaultExpanded = false,
}: LiveLanesBarViewProps) {
  const [expanded, setExpanded] = useState(defaultExpanded);
  const containerRef = useRef<HTMLDivElement>(null);

  // Close drawer on outside click or Escape
  useEffect(() => {
    if (!expanded) return;
    const onDocClick = (e: MouseEvent) => {
      if (containerRef.current && !containerRef.current.contains(e.target as Node)) {
        setExpanded(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setExpanded(false);
    };
    document.addEventListener("mousedown", onDocClick);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDocClick);
      document.removeEventListener("keydown", onKey);
    };
  }, [expanded]);

  const openLanes = sessions.reduce((sum, s) => sum + (s.lanes || 0), 0);
  const readyLanes = sessions.reduce((sum, s) => sum + (s.lanesUsable ?? s.lanes ?? 0), 0);
  const busyLanes = sessions.reduce((sum, s) => sum + (s.lanesInUse || 0), 0);
  const syncingLanes = Math.max(0, openLanes - readyLanes - busyLanes);
  const expiredCount =
    expiredSessions.length > 0 ? expiredSessions.length : chainAccounting?.expired_count || 0;
  const closedCount = chainAccounting?.closed_count || 0;

  const buckets = buildMorBuckets({
    wallet,
    sessions,
    reclaimableMor: expiredReclaimableMor,
    sessionsHydrated,
    expiredHydrated,
    accounting: chainAccounting,
  });
  const lockedMor = buckets.locked;
  const withdrawableMor = Number.parseFloat(wallet?.stakesAvailable || "0") || 0;

  const planRunning = plan?.state === "running";

  return (
    <div
      ref={containerRef}
      className="relative border-b border-stone-800/90 bg-stone-950/90 backdrop-blur-sm px-3 sm:px-6 lg:px-8 py-1.5 z-20"
      data-testid="live-lanes-bar"
    >
      <div className="max-w-7xl mx-auto flex flex-wrap items-center gap-x-3 gap-y-1.5 text-[11px] font-mono">
        {/* Open / Ready lanes */}
        <button
          type="button"
          onClick={() => setExpanded((v) => !v)}
          className={`inline-flex items-center gap-1.5 px-2 py-0.5 rounded-[3px] border transition-colors ${
            readyLanes > 0
              ? "bg-green-950/50 border-green-500/35 text-green-300 hover:border-green-400/60"
              : "bg-stone-900/90 border-stone-700/80 text-stone-400 hover:border-stone-500"
          }`}
          title="Open inference lanes currently ready for chat and API requests"
        >
          <span
            className={`w-1.5 h-1.5 rounded-full ${
              readyLanes > 0 ? "bg-green-400 animate-pulse" : "bg-stone-500"
            }`}
          />
          <span className="font-semibold">{readyLanes}</span>
          <span className="uppercase tracking-wider text-[10px] opacity-80">Open</span>
        </button>

        {/* Active / Busy in-flight lanes */}
        <span
          className={`inline-flex items-center gap-1.5 px-2 py-0.5 rounded-[3px] border ${
            busyLanes > 0
              ? "bg-cyan-950/50 border-cyan-500/40 text-cyan-300"
              : "bg-stone-900/60 border-stone-800 text-stone-500"
          }`}
          title="Lanes currently streaming an active inference request"
        >
          <span
            className={`w-1.5 h-1.5 rounded-full ${
              busyLanes > 0 ? "bg-cyan-400 animate-ping" : "bg-stone-600"
            }`}
          />
          <span className="font-semibold">{busyLanes}</span>
          <span className="uppercase tracking-wider text-[10px] opacity-80">Active</span>
        </span>

        {/* Syncing (cooldown) if any */}
        {syncingLanes > 0 && (
          <span
            className="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-[3px] border bg-sky-950/40 border-sky-500/30 text-sky-300"
            title="Freshly staked lanes finishing provider sync cooldown"
          >
            <span className="w-1.5 h-1.5 rounded-full bg-sky-400 animate-pulse" />
            <span className="font-semibold">{syncingLanes}</span>
            <span className="uppercase tracking-wider text-[10px] opacity-80">Syncing</span>
          </span>
        )}

        {/* Expired / Reclaimable */}
        {expiredCount > 0 && (
          <Link
            to="/admin/sessions"
            className="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-[3px] border bg-amber-950/50 border-amber-500/40 text-amber-300 hover:border-amber-400 transition-colors"
            title="Expired sessions ready to close and reclaim"
          >
            <span className="w-1.5 h-1.5 rounded-full bg-amber-400" />
            <span className="font-semibold">{expiredCount}</span>
            <span className="uppercase tracking-wider text-[10px]">Reclaim</span>
          </Link>
        )}

        {/* Closed / 24h Hold */}
        {(lockedMor > 0.0001 || withdrawableMor > 0.0001 || closedCount > 0) && (
          <Link
            to="/admin/wallet"
            className={`inline-flex items-center gap-1.5 px-2 py-0.5 rounded-[3px] border transition-colors ${
              withdrawableMor > 0.0001
                ? "bg-emerald-950/50 border-emerald-500/40 text-emerald-300 hover:border-emerald-400"
                : "bg-stone-900/80 border-stone-700/80 text-stone-300 hover:border-stone-500"
            }`}
            title="Closed session collateral in Base Diamond ~24h hold (auto-withdraws on unlock)"
          >
            <span className="uppercase tracking-wider text-[10px] text-stone-400">
              {withdrawableMor > 0.0001 ? "Unlocked" : "Closed Hold"}
            </span>
            <span className="font-semibold text-amber-300">
              {formatMor(withdrawableMor > 0.0001 ? withdrawableMor : lockedMor)} MOR
            </span>
          </Link>
        )}

        {/* Divider */}
        <span className="hidden md:inline-block h-3.5 w-px bg-stone-800" />

        {/* Live model availability chips */}
        <div className="hidden md:flex items-center gap-1.5 min-w-0 flex-1 overflow-x-auto no-scrollbar">
          {sessions.length > 0 ? (
            sessions.slice(0, 4).map((s) => {
              const usable = s.lanesUsable ?? s.lanes;
              const rem = formatRemaining(s.expiresAt);
              return (
                <Link
                  key={s.id}
                  to="/admin/chat"
                  className="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-[3px] bg-stone-900/90 border border-stone-700/70 hover:border-green-500/50 text-stone-200 transition-colors flex-shrink-0"
                  title={`${s.model} on ${s.providerEndpoint || s.provider || "provider"} (${usable}/${s.lanes} usable, ${rem} left)`}
                >
                  <span className="truncate max-w-[140px]">{s.model}</span>
                  <span className="text-green-400 font-semibold">{usable}x</span>
                  <span className="text-stone-500">{rem}</span>
                </Link>
              );
            })
          ) : (
            <Link
              to="/admin/stake-plans"
              className="text-stone-500 hover:text-stone-300 transition-colors truncate"
            >
              {plan?.waitingForMor
                ? "0 lanes open · Auto-Staker waiting for MOR unlock or deposit →"
                : "No open lanes · Stake a model or start Auto-Staker →"}
            </Link>
          )}
          {sessions.length > 4 && (
            <button
              type="button"
              onClick={() => setExpanded(true)}
              className="text-stone-400 hover:text-white px-1.5 py-0.5"
            >
              +{sessions.length - 4} more
            </button>
          )}
        </div>

        {/* Right: Auto-Staker pill + Details toggle */}
        <div className="ml-auto flex items-center gap-2 flex-shrink-0">
          {plan && (
            <Link
              to="/admin/stake-plans"
              className={`inline-flex items-center gap-1.5 px-2 py-0.5 rounded-[3px] border transition-colors ${
                planRunning
                  ? plan.waitingForMor
                    ? "bg-amber-950/40 border-amber-500/35 text-amber-300 hover:border-amber-400"
                    : "bg-green-950/40 border-green-500/35 text-green-300 hover:border-green-400"
                  : "bg-stone-900/70 border-stone-800 text-stone-500 hover:text-stone-300"
              }`}
              title={
                plan.planName
                  ? `Auto-Staker (${plan.planName}): ${plan.actualTotal}/${plan.targetTotal} lanes`
                  : "Auto-Staker status"
              }
            >
              <span
                className={`w-1.5 h-1.5 rounded-full ${
                  planRunning
                    ? plan.waitingForMor
                      ? "bg-amber-400 animate-pulse"
                      : "bg-green-400"
                    : "bg-stone-600"
                }`}
              />
              <span className="uppercase tracking-wider text-[10px]">Auto-Staker</span>
              <span className="font-semibold">
                {planRunning
                  ? plan.waitingForMor
                    ? `${plan.actualTotal}/${plan.targetTotal} WAIT`
                    : `${plan.actualTotal}/${plan.targetTotal}`
                  : "OFF"}
              </span>
            </Link>
          )}

          <button
            type="button"
            onClick={() => setExpanded((v) => !v)}
            className="inline-flex items-center gap-1 px-2 py-0.5 rounded-[3px] bg-stone-900 border border-stone-700/80 text-stone-300 hover:text-white hover:border-stone-500 transition-colors"
            aria-expanded={expanded}
          >
            <span>Lanes</span>
            <span className="text-[9px]">{expanded ? "▲" : "▼"}</span>
          </button>
        </div>
      </div>

      {/* Expandable Live Lanes Inspector Drawer */}
      {expanded && (
        <div className="absolute left-3 right-3 sm:left-6 sm:right-6 lg:left-8 lg:right-8 top-full mt-1 max-w-7xl mx-auto bg-stone-900 border border-stone-700 rounded-[3px] shadow-2xl p-4 z-50">
          <div className="flex flex-wrap items-center justify-between gap-2 pb-3 border-b border-stone-800">
            <div>
              <div className="text-xs font-semibold text-white uppercase tracking-wider">
                Live Lane &amp; Session Monitor
              </div>
              <div className="text-[11px] text-stone-400">
                Real-time view across open, active, expired, and 24h-hold collateral
              </div>
            </div>
            <div className="flex items-center gap-2 text-xs">
              <Link
                to="/admin/chat"
                onClick={() => setExpanded(false)}
                className="px-2.5 py-1 rounded-[3px] bg-green-600/20 border border-green-500/40 text-green-300 hover:bg-green-600/30 transition-colors"
              >
                Open Chat
              </Link>
              <Link
                to="/admin/sessions"
                onClick={() => setExpanded(false)}
                className="px-2.5 py-1 rounded-[3px] bg-stone-800 border border-stone-700 text-stone-200 hover:border-stone-500 transition-colors"
              >
                Sessions
              </Link>
              <Link
                to="/admin/stake-plans"
                onClick={() => setExpanded(false)}
                className="px-2.5 py-1 rounded-[3px] bg-stone-800 border border-stone-700 text-stone-200 hover:border-stone-500 transition-colors"
              >
                Auto-Staker
              </Link>
            </div>
          </div>

          <div className="grid grid-cols-2 sm:grid-cols-4 gap-2 my-3 font-mono text-xs">
            <div className="bg-stone-950/70 border border-stone-800 rounded-[3px] p-2.5">
              <div className="text-[10px] text-stone-500 uppercase">Open / Ready</div>
              <div className="text-lg font-semibold text-green-400 mt-0.5">
                {readyLanes}
                <span className="text-xs text-stone-500 font-normal"> / {openLanes}</span>
              </div>
            </div>
            <div className="bg-stone-950/70 border border-stone-800 rounded-[3px] p-2.5">
              <div className="text-[10px] text-stone-500 uppercase">Active In-Flight</div>
              <div className="text-lg font-semibold text-cyan-400 mt-0.5">{busyLanes}</div>
            </div>
            <div className="bg-stone-950/70 border border-stone-800 rounded-[3px] p-2.5">
              <div className="text-[10px] text-stone-500 uppercase">Expired / Reclaim</div>
              <div className="text-lg font-semibold text-amber-400 mt-0.5">{expiredCount}</div>
            </div>
            <div className="bg-stone-950/70 border border-stone-800 rounded-[3px] p-2.5">
              <div className="text-[10px] text-stone-500 uppercase">Closed 24h Hold</div>
              <div className="text-lg font-semibold text-stone-200 mt-0.5">
                {formatMor(lockedMor)} <span className="text-xs text-stone-500">MOR</span>
              </div>
            </div>
          </div>

          {sessions.length > 0 ? (
            <div className="overflow-x-auto max-h-60 overflow-y-auto border border-stone-800 rounded-[3px]">
              <table className="w-full text-xs font-mono">
                <thead className="bg-stone-950/80 text-[10px] text-stone-500 uppercase border-b border-stone-800">
                  <tr>
                    <th className="text-left px-3 py-1.5">Model</th>
                    <th className="text-left px-3 py-1.5">Provider</th>
                    <th className="text-left px-3 py-1.5">Lanes</th>
                    <th className="text-left px-3 py-1.5">Stake</th>
                    <th className="text-left px-3 py-1.5">Remaining</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-stone-800/70">
                  {sessions.map((s) => (
                    <tr key={s.id} className="hover:bg-stone-800/40">
                      <td className="px-3 py-2 text-white font-medium">{s.model}</td>
                      <td className="px-3 py-2 text-stone-400">{s.providerEndpoint || s.provider || "—"}</td>
                      <td className="px-3 py-2">
                        <span className="text-green-400">{s.lanesUsable ?? s.lanes} ready</span>
                        {s.lanesInUse > 0 && <span className="text-cyan-400 ml-2">{s.lanesInUse} busy</span>}
                      </td>
                      <td className="px-3 py-2 text-stone-300">{s.stakeAmount}</td>
                      <td className="px-3 py-2 text-stone-300">{formatRemaining(s.expiresAt)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          ) : (
            <div className="text-xs text-stone-400 bg-stone-950/60 border border-stone-800 rounded-[3px] px-3 py-3">
              No active lanes open right now.{" "}
              {lockedMor > 0.0001 && (
                <span>
                  <strong className="text-amber-300">{formatMor(lockedMor)} MOR</strong> from closed sessions
                  is clearing the Base Diamond ~24h hold and will auto-withdraw back to your wallet.{" "}
                </span>
              )}
              Liquid wallet balance: <strong className="text-white">{formatMor(buckets.wallet)} MOR</strong>.
            </div>
          )}
        </div>
      )}
    </div>
  );
}

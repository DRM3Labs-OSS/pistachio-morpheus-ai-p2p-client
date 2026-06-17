import { useState, useEffect, useCallback } from "react";
import { PageHeader } from "../../components/PageHeader";
import { SessionTracerIcon } from "../../components/nav/icons";
import { fetchApi } from "../../api/client";
import type { Claim, ClaimEvent } from "./types";
import { ClaimsList } from "./ClaimsList";
import { EventLog } from "./EventLog";

export function Claims() {
  const [claims, setClaims] = useState<Claim[]>([]);
  const [events, setEvents] = useState<ClaimEvent[]>([]);
  const [selectedClaim, setSelectedClaim] = useState<string | null>(null);
  const [autoRefresh, setAutoRefresh] = useState(true);

  const fetchData = useCallback(async () => {
    const [claimsRes, eventsRes] = await Promise.all([
      fetchApi<{ claims: Claim[]; total: number }>("/api/claims"),
      fetchApi<{ events: ClaimEvent[]; total: number }>(
        selectedClaim
          ? `/api/claims/events?limit=200&claim_id=${selectedClaim}`
          : "/api/claims/events?limit=200",
      ),
    ]);
    if (claimsRes.ok && claimsRes.data) setClaims(claimsRes.data.claims || []);
    if (eventsRes.ok && eventsRes.data) setEvents(eventsRes.data.events || []);
  }, [selectedClaim]);

  useEffect(() => {
    fetchData();
    if (!autoRefresh) return;
    const iv = setInterval(fetchData, 5000);
    return () => clearInterval(iv);
  }, [autoRefresh, fetchData]);

  const releaseClaim = async (claimId: string) => {
    await fetch(`/admin/api/claims/${claimId}`, { method: "DELETE" });
    fetchData();
  };

  const totalRequests = claims.reduce((s, c) => s + c.requests_count, 0);
  const totalErrors = claims.reduce((s, c) => s + c.errors_count, 0);
  const models = [...new Set(claims.map((c) => c.model_id))];

  const filteredEvents = selectedClaim
    ? events.filter((e) => e.claim_id === selectedClaim)
    : events;

  const stats = [
    { label: "ACTIVE CLAIMS", value: claims.length, color: "text-cyan-400" },
    { label: "MODELS", value: models.length, color: "text-white" },
    { label: "REQUESTS", value: totalRequests, color: "text-green-400" },
    {
      label: "ERRORS",
      value: totalErrors,
      color: totalErrors > 0 ? "text-red-400" : "text-stone-500",
    },
    { label: "EVENTS", value: events.length, color: "text-stone-400" },
  ];

  return (
    <div className="space-y-4">
      <PageHeader icon={<SessionTracerIcon />} title="Session Claims">
        <div className="flex items-center gap-3">
          <button
            onClick={() => setAutoRefresh(!autoRefresh)}
            className={`px-3 py-1.5 text-xs font-mono border transition-colors ${
              autoRefresh
                ? "bg-green-500/10 text-green-400 border-green-500/30"
                : "bg-stone-800 text-stone-500 border-stone-700"
            }`}
          >
            {autoRefresh ? "LIVE" : "PAUSED"}
          </button>
        </div>
      </PageHeader>

      {/* Stats */}
      <div className="grid grid-cols-2 sm:grid-cols-5 gap-2">
        {stats.map(({ label, value, color }) => (
          <div
            key={label}
            className="bg-stone-800 border border-stone-700 px-3 py-2 text-center"
          >
            <div className={`text-lg font-mono font-bold ${color}`}>
              {value}
            </div>
            <div className="text-[9px] text-stone-500 tracking-widest mt-0.5">
              {label}
            </div>
          </div>
        ))}
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
        <div className="lg:col-span-1">
          <ClaimsList
            claims={claims}
            selectedClaim={selectedClaim}
            setSelectedClaim={setSelectedClaim}
            releaseClaim={releaseClaim}
          />
        </div>
        <div className="lg:col-span-2">
          <EventLog events={filteredEvents} selectedClaim={selectedClaim} />
        </div>
      </div>
    </div>
  );
}

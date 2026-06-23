import { Card, CardContent, CardHeader } from "../../components/Card";
import { Table } from "./docsPrimitives";

export function TcpPistachioConfig() {
  return (
    <>
      {/* ── Pistachio Configuration ── */}
      <div className="border-t border-stone-700 pt-4 mt-2">
        <h2 className="text-lg font-bold text-white mb-1">
          Pistachio Configuration
        </h2>
        <p className="text-xs text-stone-500 mb-4">
          How Pistachio connects to the Morpheus protocol. These are our
          settings, not protocol rules.
        </p>
      </div>

      <Card>
        <CardHeader title="Timeouts" />
        <CardContent>
          <Table
            headers={["Operation", "Timeout", "Notes"]}
            rows={[
              ["TCP connect", "10s", "Provider endpoint unreachable"],
              ["session.request", "30s", "Approval generation"],
              ["session.prompt", "90s", "AI inference varies by model"],
              ["session.report", "15s", "Receipt signing is fast"],
              ["Overall (3 retries)", "180s", "Wraps all attempts"],
              [
                "Post-openSession cooldown",
                "30s",
                "Provider needs to index from chain",
              ],
            ]}
          />
        </CardContent>
      </Card>

      <Card>
        <CardHeader title="Provider Selection" />
        <CardContent className="space-y-3">
          <Table
            headers={["Behavior", "Setting", "Source"]}
            rows={[
              [
                "Blocked provider skip",
                "Hardcoded blocklist + circuit breaker",
                "src/provider/mod.rs",
              ],
              [
                "Endpoint bridge (delegation)",
                "Bid-ID lookup on address mismatch",
                "src/inference/chat.rs",
              ],
              [
                "Per-session semaphore (client-side)",
                "1 concurrent per session",
                "src/lane/mod.rs",
              ],
              [
                "ECIES retry on key exchange race",
                "Re-init + re-prompt once",
                "src/provider/client.rs",
              ],
              [
                "Session init mutex",
                "Global lock on session.request",
                "src/provider/client.rs",
              ],
            ]}
          />
        </CardContent>
      </Card>

      <Card>
        <CardHeader title="Session Claim API" />
        <CardContent className="space-y-3">
          <Table
            headers={["Endpoint", "Method", "Description"]}
            rows={[
              [
                "/inference/v1/sessions/claim",
                "POST",
                "Lock a lane - get exclusive session access",
              ],
              [
                "/inference/v1/sessions/release",
                "POST",
                "Unlock a claimed session",
              ],
              [
                "/inference/v1/sessions/mine",
                "GET",
                "List claims for this API key",
              ],
              ["/admin/api/claims", "GET", "All active claims (admin)"],
              ["/admin/api/claims/events", "GET", "Claim event history"],
              ["/admin/api/claims/:id", "DELETE", "Force-release (admin)"],
            ]}
          />
          <Table
            headers={["Setting", "Default", "Notes"]}
            rows={[
              [
                "Idle auto-release",
                "5 min",
                "Pistachio releases claims with no requests for 5 min",
              ],
              [
                "Re-claim",
                "Subsecond",
                "Just an API call - no MOR, no on-chain tx",
              ],
              ["Persistence", "SQLite", "Claims survive restarts (Fly volume)"],
            ]}
          />
        </CardContent>
      </Card>
    </>
  );
}

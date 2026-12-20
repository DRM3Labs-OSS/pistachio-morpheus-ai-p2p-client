import type { ModelSpec, SessionInfo } from "../../types";

/** Extract numbered web-source links from streamed/returned content. */
export function extractSources(
  content: string,
): Array<{ title?: string; url: string }> {
  const sourceRegex = /^\s*(\d+)\.\s+\[([^\]]*)\]\((https?:\/\/[^\s)]+)\)/gm;
  const sources: Array<{ title?: string; url: string }> = [];
  let sourceMatch;
  while ((sourceMatch = sourceRegex.exec(content)) !== null) {
    sources.push({ title: sourceMatch[2], url: sourceMatch[3] });
  }
  if (sources.length === 0) {
    const bareRegex = /^\s*(\d+)\.\s+(https?:\/\/\S+)/gm;
    let bareMatch;
    while ((bareMatch = bareRegex.exec(content)) !== null) {
      sources.push({ url: bareMatch[2] });
    }
  }
  return sources;
}

/** Provider errors that justify failing over to another staked model. */
export function shouldFailover(errMsg: string): boolean {
  const lowerErr = errMsg.toLowerCase();
  return (
    lowerErr.includes("sessions_not_synced") ||
    lowerErr.includes("all_providers_failed") ||
    lowerErr.includes("provider_timeout") ||
    lowerErr.includes("did not respond") ||
    lowerErr.includes("empty response")
  );
}

/** Find a staked model that hasn't been tried yet during this send. */
export function findUntriedModel(
  models: ModelSpec[],
  sessions: SessionInfo[],
  triedModels: Set<string>,
): ModelSpec | undefined {
  const stakesByModelLocal: Record<string, number> = {};
  for (const s of sessions) {
    stakesByModelLocal[s.model] = (stakesByModelLocal[s.model] || 0) + s.lanes;
  }
  return models.find((m) => {
    const stakes =
      stakesByModelLocal[m.displayName] || stakesByModelLocal[m.id] || 0;
    return stakes > 0 && !triedModels.has(m.id);
  });
}

/** User-facing content for the "no active session" case, per view mode. */
export function noSessionContent(viewMode: string): string {
  return viewMode === "admin"
    ? "No active sessions. Go to Stake Plans to start a session and begin chatting."
    : "No active session for this model. Contact your admin to stake MOR.";
}

/** Note appended when every tried model rejected the session. */
export function triedModelsNote(triedCount: number): string {
  return triedCount > 1
    ? `\n\nTried ${triedCount} models. All rejected sessions. This usually means the Morpheus provider is lagging on chain sync. Wait a few minutes and try again.`
    : "";
}

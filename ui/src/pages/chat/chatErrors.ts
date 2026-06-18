/**
 * Error classification and user-friendly error message formatting for Chat.
 */

export function isNoSessionError(error: unknown): boolean {
  const lower = (
    typeof error === "string" ? error : String(error || "")
  ).toLowerCase();
  // Cooldown is NOT a "no session" condition — the session exists, it just
  // needs a few more seconds to sync with the provider. Classify separately
  // so the UI can render the countdown instead of "go to Stake Plans".
  if (
    lower.includes("sessions_in_cooldown") ||
    lower.includes("is syncing with the provider")
  )
    return false;
  return (
    lower.includes("no_open_lane") ||
    lower.includes("no session") ||
    lower.includes("not staked") ||
    lower.includes("no lanes") ||
    lower.includes("sessions have expired") ||
    lower.includes("open new sessions") ||
    lower.includes("no lanes configured") ||
    lower.includes("session open") ||
    lower.includes("sessions_not_synced")
  );
}

export function friendlyError(error: string): string {
  const errStr = typeof error === "string" ? error : String(error || "");
  const lower = errStr.toLowerCase();
  // Auth — neutral copy.
  if (
    lower.includes("authentication required") ||
    lower.includes("access denied") ||
    lower.includes("unauthorized") ||
    lower.includes("http 401") ||
    lower.includes("http 403")
  )
    return "Your session expired or could not be verified. Please refresh the page and sign in again.";
  // Funding pool drained
  if (lower.includes("funding_pool_drained") || lower.includes("funding pool"))
    return "The Morpheus protocol funding pool may be drained. This is a network-wide issue, not a problem with your setup. Your MOR is safe but sessions cannot close until the pool is replenished.";
  // Session not recognized by provider
  if (
    lower.includes("session cannot be loaded") ||
    lower.includes("session not found")
  )
    return "The provider doesn't recognize this session yet. This happens when sessions are newly opened or the provider is upgrading. Retrying automatically with a different session...";
  if (
    lower.includes("invalid signature") ||
    lower.includes("payload_too_large")
  )
    return "Message payload exceeded the provider limit.";
  // Sessions not synced
  if (lower.includes("sessions_not_synced"))
    return "The provider doesn't recognize any of our sessions for this model. Sessions may still be syncing after a recent stake. Try again in a minute.";
  // In-process cooldown
  if (
    lower.includes("sessions_in_cooldown") ||
    lower.includes("is syncing with the provider")
  ) {
    const m = errStr.match(/~?(\d+)s/);
    const secs = m ? parseInt(m[1], 10) : 30;
    return `Your session just opened on chain. Syncing with the provider (~${secs}s). This is normal right after a stake. Retry in a moment.`;
  }
  // All retries exhausted
  if (
    lower.includes("all_providers_failed") ||
    lower.includes("all 3 provider attempts")
  )
    return "All sessions for this model were rejected by the provider. The provider may be upgrading or our sessions haven't synced yet. Try again in a few minutes, or switch to a different model.";
  // Timeouts
  if (lower.includes("timed out after")) return errStr;
  if (lower.includes("provider_timeout"))
    return "Provider did not respond in time. Your MOR is still staked for this session. Try a different model.";
  if (lower.includes("request_timeout")) return errStr;
  // Capacity
  if (lower.includes("capacity_exceeded"))
    return "You need more stake. Stake more MOR to increase your capacity.";
  if (lower.includes("all_lanes_busy") || lower.includes("all lanes"))
    return "All inference lanes are currently in use. Wait a moment and try again.";
  // Network
  if (lower.includes("tcp_connect"))
    return "Could not reach the AI provider. The network may be congested. Try again in a moment.";
  if (lower.includes("no_endpoint"))
    return "No provider endpoint available for this model. The provider may be offline or restarting. Try again in a moment.";
  // Parse/crypto errors
  if (
    lower.includes("parse response failed") ||
    lower.includes("parse_error") ||
    lower.includes("trailing characters")
  )
    return "The provider returned a response that could not be decoded. This usually means the session key exchange failed. Try again or select a different model.";
  // Semaphore / internal
  if (lower.includes("semaphore"))
    return "Internal concurrency limit reached. Try again in a moment.";
  // HTTP errors
  if (lower.includes("http 5"))
    return "The server encountered an internal error. Try again in a moment.";
  if (lower.includes("http 4")) return `Request error: ${errStr}`;
  // RPC errors (catch-all for provider errors)
  if (lower.includes("rpc error")) {
    const cleaned = errStr
      .replace(/\[provider\/provider\]\s*/g, "")
      .replace(/\[provider\]\s*/g, "")
      .replace(/RPC error:\s*/i, "")
      .trim();
    const hexOnly = /^(?:0x)?[0-9a-fA-F]+$/.test(cleaned.replace(/\s+/g, ""));
    if (hexOnly && cleaned.replace(/\s+/g, "").length >= 40) {
      return "The provider's response couldn't be read. This sometimes happens on the first request after opening a session. Try sending your message again.";
    }
    return `Provider error: ${cleaned}`;
  }
  // Transform internal prefixes into user-visible source labels
  if (/\[pistachio\]/i.test(errStr)) {
    return "Pistachio: " + errStr.replace(/\[pistachio\]\s*/gi, "").trim();
  }
  if (/\[provider\/[^\]]*\]/.test(errStr) || /\[provider\]/.test(errStr)) {
    return (
      "Provider: " +
      errStr
        .replace(/\[provider\/[^\]]*\]\s*/g, "")
        .replace(/\[provider\]\s*/g, "")
        .trim()
    );
  }
  return errStr.trim();
}

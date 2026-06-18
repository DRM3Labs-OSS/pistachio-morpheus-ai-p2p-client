/**
 * AuthGate — Gateway authentication prompt.
 *
 * Shows when the SDK requires auth (gateway mode) and no gateway API key is set.
 * In local mode (pistachio serve), auth is off and this never appears.
 * The gateway API key is held in memory only. Never persisted to disk or localStorage.
 */

import { useState } from "react";
import { setGatewayKey } from "../api/client";

interface AuthGateProps {
  onAuthenticated: () => void;
}

export function AuthGate({ onAuthenticated }: AuthGateProps) {
  const [key, setKey] = useState("");
  const [error, setError] = useState("");
  const [checking, setChecking] = useState(false);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = key.trim();
    if (!trimmed) return;

    setChecking(true);
    setError("");

    try {
      // Test the key against /admin/api/auth/me
      const resp = await fetch("/admin/api/auth/me", {
        headers: { Authorization: `Bearer ${trimmed}` },
      });

      if (resp.ok) {
        setGatewayKey(trimmed);
        onAuthenticated();
      } else if (resp.status === 401 || resp.status === 403) {
        // Neutral copy: we can't actually distinguish "user typed wrong key"
        // from "backend has no auth source configured" client-side, so the
        // message must work for both without blaming the user or revealing
        // implementation state. Don't reference "API key", "Bearer", etc.
        setError(
          "Could not verify access. Please check your credentials and try again.",
        );
      } else {
        // Same principle for unexpected statuses — neutral, generic.
        setError(
          "Service is temporarily unavailable. Please check back in a moment.",
        );
      }
    } catch (err) {
      setError(
        "Could not reach the service. Please check your connection and try again.",
      );
    } finally {
      setChecking(false);
    }
  };

  return (
    <div
      style={{
        minHeight: "100vh",
        background: "#0c0a09",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        fontFamily: "'IBM Plex Sans', sans-serif",
      }}
    >
      <div style={{ width: "100%", maxWidth: "420px", padding: "2rem" }}>
        {/* Logo */}
        <div style={{ textAlign: "center", marginBottom: "2rem" }}>
          <div
            style={{
              fontSize: "1.5rem",
              fontWeight: 700,
              color: "#15803d",
              marginBottom: "0.5rem",
            }}
          >
            Pistachio
          </div>
          <div style={{ fontSize: "0.75rem", color: "#a8a29e" }}>
            AI Inference Gateway
          </div>
        </div>

        {/* Auth card */}
        <div
          style={{
            background: "#1c1917",
            border: "1px solid #44403c",
            padding: "1.5rem",
          }}
        >
          <div
            style={{
              fontSize: "0.8rem",
              color: "#fafaf9",
              fontWeight: 600,
              marginBottom: "1rem",
            }}
          >
            Authentication Required
          </div>
          <div
            style={{
              fontSize: "0.65rem",
              color: "#a8a29e",
              marginBottom: "1.25rem",
              lineHeight: 1.6,
            }}
          >
            Enter your access key to continue.
          </div>

          <form onSubmit={handleSubmit}>
            <input
              type="password"
              value={key}
              onChange={(e) => setKey(e.target.value)}
              placeholder="pst_..."
              autoFocus
              style={{
                width: "100%",
                background: "#0c0a09",
                border: "1px solid #44403c",
                color: "#22d3ee",
                padding: "0.6rem 0.75rem",
                fontSize: "0.75rem",
                fontFamily: "inherit",
                marginBottom: "0.75rem",
                outline: "none",
                boxSizing: "border-box",
              }}
              onFocus={(e) => (e.target.style.borderColor = "#15803d")}
              onBlur={(e) => (e.target.style.borderColor = "#44403c")}
            />

            {error && (
              <div
                style={{
                  fontSize: "0.65rem",
                  color: "#ef4444",
                  marginBottom: "0.75rem",
                }}
              >
                {error}
              </div>
            )}

            <button
              type="submit"
              disabled={checking || !key.trim()}
              style={{
                width: "100%",
                background: "#15803d",
                color: "#000",
                border: "none",
                padding: "0.6rem",
                fontSize: "0.75rem",
                fontWeight: 600,
                fontFamily: "inherit",
                cursor: checking ? "wait" : "pointer",
                opacity: checking || !key.trim() ? 0.5 : 1,
              }}
            >
              {checking ? "Verifying..." : "Authenticate"}
            </button>
          </form>

          <div
            style={{
              fontSize: "0.55rem",
              color: "#78716c",
              marginTop: "1rem",
              lineHeight: 1.5,
            }}
          >
            Gateway API keys are held in memory only. Never saved to disk.
            Refresh the page to clear.
          </div>
        </div>
      </div>
    </div>
  );
}

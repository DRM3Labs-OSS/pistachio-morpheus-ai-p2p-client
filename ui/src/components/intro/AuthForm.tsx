import { useState } from "react";

interface AuthFormProps {
  onAuthenticated?: () => void;
  onComplete: () => void;
  setPhase: (
    phase: "matrix" | "glitch" | "reveal" | "auth" | "fadeout",
  ) => void;
}

export function AuthForm({
  onAuthenticated,
  onComplete,
  setPhase,
}: AuthFormProps) {
  const [authKey, setAuthKey] = useState("");
  const [authError, setAuthError] = useState("");
  const [authChecking, setAuthChecking] = useState(false);

  return (
    <div
      className="w-full max-w-sm transition-opacity duration-500"
      style={{ opacity: 1 }}
    >
      <form
        onSubmit={async (e) => {
          e.preventDefault();
          const trimmed = authKey.trim();
          if (!trimmed) return;
          setAuthChecking(true);
          setAuthError("");
          try {
            const resp = await fetch("/admin/api/auth/me", {
              headers: { Authorization: `Bearer ${trimmed}` },
            });
            if (resp.ok) {
              const { setGatewayKey } = await import("../../api/client");
              setGatewayKey(trimmed);
              setPhase("fadeout");
              setTimeout(() => {
                onAuthenticated?.();
                onComplete();
              }, 500);
            } else {
              setAuthError("Invalid API key");
            }
          } catch {
            setAuthError("Connection failed");
          }
          setAuthChecking(false);
        }}
      >
        <input
          type="password"
          value={authKey}
          onChange={(e) => setAuthKey(e.target.value)}
          placeholder="Enter API key (pst_...)"
          autoFocus
          className="w-full px-4 py-3 text-sm font-mono bg-black/60 border border-green-500/30 text-green-400 placeholder-green-800 outline-none focus:border-green-500"
        />
        {authError && <p className="mt-2 text-xs text-red-400">{authError}</p>}
        <button
          type="submit"
          disabled={authChecking || !authKey.trim()}
          className="w-full mt-3 px-4 py-3 text-sm font-bold tracking-wider bg-green-500 text-black disabled:opacity-40 hover:bg-green-400 transition-colors"
        >
          {authChecking ? "VERIFYING..." : "AUTHENTICATE"}
        </button>
        <p className="mt-3 text-[10px] text-green-800 text-center tracking-wider">
          Key held in memory only. Refresh to clear.
        </p>
      </form>
    </div>
  );
}

import { useState, useCallback, useEffect, useRef } from "react";
import { API_BASE } from "./api/client/base";
import { useDataStore, startBackgroundRefresh } from "./stores/dataStore";

// ─── Onboarding stages ──────────────────────────────────────────────────────
// Each stage blocks until satisfied. No skipping, no partial state.
//   1. wallet   — PISTACHIO_PRIVATE_KEY must exist
//   2. attest   — one-time derived-key attestation to chain
//   3. splash   — Morpheus → Pistachio animation (data already loaded)
//   4. ready    — dashboard, fully hydrated

export type OnboardingStage =
  | "checking"
  | "wallet"
  | "rpc_setup"
  | "attest"
  | "splash"
  | "ready";

export interface OnboardingState {
  stage: OnboardingStage;
  dataReady: boolean;
  walletAddress: string;
  ethBalance: string;
  morBalance: string;
  sdkVersion: string;
  handleSplashDone: () => void;
  handleRetry: () => void;
}

export function useOnboarding(): OnboardingState {
  const alreadyBooted = sessionStorage.getItem("pistachio_booted") === "1";
  const [stage, setStage] = useState<OnboardingStage>("checking");
  const [splashDone, setSplashDone] = useState(alreadyBooted);
  const [dataReady, setDataReady] = useState(false);
  const [walletAddress, setWalletAddress] = useState("");
  const [ethBalance, setEthBalance] = useState("");
  const [morBalance, setMorBalance] = useState("");
  const [, setStatusError] = useState("");
  const [sdkVersion, setSdkVersion] = useState(
    typeof __APP_VERSION__ !== "undefined" ? __APP_VERSION__ : "",
  );
  const { initialize } = useDataStore();

  // Remove the HTML pre-splash black overlay as soon as React mounts
  useEffect(() => {
    const el = document.getElementById("pre-splash");
    if (el) el.remove();
  }, []);

  // Run checks + data loading ONCE on mount, in parallel with splash.
  const didRun = useRef(false);
  useEffect(() => {
    if (didRun.current) return;
    didRun.current = true;

    (async () => {
      // Wait for backend to be ready (server may take 1-5s to start)
      // Show splash (IntroScreen) the entire time — never flash an error state
      let data: any = null;
      for (let attempt = 0; attempt < 30; attempt++) {
        try {
          const resp = await fetch(API_BASE + "/inference/api/sdk/status");
          if (resp.ok) {
            const d = await resp.json();
            // Only accept a definitive response — not a transient "setup" during server init
            if (d.mode && d.mode !== "loading") {
              data = d;
              break;
            }
          }
        } catch {}
        await new Promise((r) => setTimeout(r, 500));
      }
      if (!data) {
        // Backend never responded after 15s — show connection error, not "no wallet"
        setStatusError("Cannot connect to Pistachio backend. Is it running?");
        setStage("splash");
        return;
      }
      try {
        if (data.version) setSdkVersion(data.version);

        if (!data.hasWallet) {
          setStage("wallet");
          return;
        }

        if (data.mode === "setup_rpc") {
          setStage("rpc_setup");
          return;
        }

        const addr = data.pass?.wallet || data.walletAddress || "";
        setWalletAddress(addr);
        if (data.eth) setEthBalance(data.eth);
        if (data.mor) setMorBalance(data.mor);

        // chain errors: tell the user what's actually wrong
        if (data.mode === "error" && data.error) {
          setStatusError(
            data.error.includes("chain") || data.error.includes("network")
              ? "Cannot connect to the Morpheus network. It may be temporarily unavailable."
              : data.error,
          );
        }

        const isGateway = !!data.isGateway;

        // Hosted gateway ALWAYS needs a Bearer in JS memory for inference
        // calls regardless of `data.mode`. Previously the mode==='full'
        // branch returned early and skipped this fetch — which left chat
        // hitting /inference/v1/chat/completions with no Authorization
        // header, getting 401, and rendering the friendly "session expired"
        // error in the chat bubble. Run the key fetch FIRST whenever we're
        // on a gateway, then continue with whichever splash branch is right.
        if (isGateway) {
          try {
            const keysResp = await fetch(API_BASE + "/admin/api/keys");
            const keys = await keysResp.json();
            const keyList = keys?.keys || [];
            if (keyList.length > 0 && keyList[0].key) {
              const { setGatewayKey } = await import("./api/client");
              setGatewayKey(keyList[0].key);
            }
          } catch {}
        }

        setStage("splash");
        await initialize();
        startBackgroundRefresh(30000);
        setDataReady(true);
      } catch {
        setStage("wallet");
      }
    })();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Transition to dashboard when BOTH splash is done AND data is ready
  useEffect(() => {
    if (splashDone && dataReady) {
      // Smooth body background transition
      document.body.style.transition = "background-color 0.5s ease-out";
      document.body.style.backgroundColor = "#1c1917";
      sessionStorage.setItem("pistachio_booted", "1");
      setStage("ready");
    }
  }, [splashDone, dataReady]);

  const handleSplashDone = useCallback(() => setSplashDone(true), []);

  const handleRetry = useCallback(() => {
    useDataStore.setState({ initialized: false, error: null });
    window.location.reload();
  }, []);

  return {
    stage,
    dataReady,
    walletAddress,
    ethBalance,
    morBalance,
    sdkVersion,
    handleSplashDone,
    handleRetry,
  };
}

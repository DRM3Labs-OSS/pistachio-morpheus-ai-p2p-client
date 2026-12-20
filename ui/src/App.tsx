import { BrowserRouter } from "react-router-dom";
import { IntroScreen } from "./components/IntroScreen";
import { WalletSetupScreen } from "./components/WalletSetupScreen";
import { RpcSetupScreen } from "./components/RpcSetupScreen";
import { AppRoutes, ScrollToTop } from "./AppRoutes";
import { useOnboarding } from "./useOnboarding";

// ─── Main App ───────────────────────────────────────────────────────────────

export default function App() {
  const { stage, dataReady, sdkVersion, handleSplashDone, handleRetry } =
    useOnboarding();

  // ── Render by stage ────────────────────────────────────────────────────────

  // Splash plays from the start. Checks + data load during the animation.
  // ONE screen from mount to dashboard. No intermediate screens.
  if (stage === "checking" || stage === "splash") {
    return (
      <IntroScreen
        onComplete={handleSplashDone}
        minDuration={2500}
        holdUntilReady={!dataReady}
      />
    );
  }

  // No wallet key detected — show key input form
  if (stage === "wallet") {
    return <WalletSetupScreen onComplete={handleRetry} version={sdkVersion} />;
  }

  // Wallet connected but no RPC endpoint configured
  if (stage === "rpc_setup") {
    return <RpcSetupScreen onComplete={handleRetry} version={sdkVersion} />;
  }

  // Stage 5: Ready — dashboard (bg-black prevents any white flash during mount)
  return (
    <div
      className="min-h-screen bg-stone-900"
      style={{ backgroundColor: "#1c1917" }}
    >
      <BrowserRouter
        future={{ v7_startTransition: true, v7_relativeSplatPath: true }}
      >
        <ScrollToTop />
        <AppRoutes onReady={() => {}} />
      </BrowserRouter>
    </div>
  );
}

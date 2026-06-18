import { MatrixRain } from "./intro/MatrixRain";
import { StartupSteps } from "./intro/StartupSteps";
import { AuthForm } from "./intro/AuthForm";
import { StageStatus } from "./intro/StageStatus";
import { IntroChrome } from "./intro/IntroChrome";
import {
  useIntroAnimation,
  type OnboardingStage,
} from "./intro/useIntroAnimation";

interface IntroScreenProps {
  onComplete: () => void;
  minDuration?: number;
  needsAuth?: boolean;
  onAuthenticated?: () => void;
  bootStatus?: string;
  stage?: OnboardingStage;
  onWalletRetry?: () => void;
  holdUntilReady?: boolean;
}

export function IntroScreen({
  onComplete,
  minDuration: _minDuration = 2500,
  onAuthenticated,
  bootStatus,
  stage,
  onWalletRetry,
  holdUntilReady = false,
}: IntroScreenProps) {
  const { phase, setPhase, glitchOffset, logoGlitch, revealColor, dimensions } =
    useIntroAnimation({ onComplete, holdUntilReady, stage });

  return (
    <div
      className={`fixed inset-0 z-[9999] flex items-center justify-center overflow-hidden transition-all duration-[800ms] ease-out ${
        phase === "fadeout" ? "opacity-0 scale-105" : "opacity-100 scale-100"
      }`}
      style={{
        transform: `translate(${glitchOffset.x}px, ${glitchOffset.y}px)`,
        backgroundColor: phase === "fadeout" ? "#1c1917" : "#000000",
      }}
    >
      {/* Matrix rain background */}
      <MatrixRain width={dimensions.width} height={dimensions.height} />

      {/* Scanlines */}
      <div
        className="absolute inset-0 pointer-events-none"
        style={{
          background:
            "repeating-linear-gradient(0deg, transparent, transparent 2px, rgba(0,0,0,0.2) 2px, rgba(0,0,0,0.2) 4px)",
        }}
      />

      {/* Center content */}
      <div
        className="relative z-10 flex flex-col items-center gap-12"
        style={{ marginTop: "-80px" }}
      >
        {/* Morpheus wings logo */}
        <div
          className={`relative transition-all duration-300 ${
            phase === "glitch"
              ? "scale-110"
              : phase === "reveal"
                ? "scale-100"
                : ""
          }`}
        >
          <svg
            width="160"
            height="72"
            viewBox="0 0 89 40"
            fill="none"
            xmlns="http://www.w3.org/2000/svg"
            className="md:w-[200px] md:h-[90px]"
            style={{
              filter:
                phase === "glitch"
                  ? "drop-shadow(0 0 12px #15803d) drop-shadow(0 0 24px #15803d)"
                  : "drop-shadow(0 0 6px rgba(34, 197, 94, 0.4))",
            }}
          >
            <path
              d="M44.5031 36.7108L52.2884 27.0574V39.5L75.154 30.3296L78.4294 22.9099L58.8453 30.8065V28.0173L80.2346 19.2454L83.6775 11.7472L58.7647 21.8776V19.1669L85.7246 7.99814L89 0.5L56.3826 13.818C56.3826 13.818 53.5973 14.8563 52.369 16.8486L44.5031 26.5805L36.6372 16.8486C35.4089 14.8563 32.6236 13.818 32.6236 13.818L0 0.5L3.27539 7.99814L30.2415 19.1608V21.8715L5.32871 11.7472L8.77159 19.2454L30.1609 28.0173V30.8065L10.5768 22.9099L13.8522 30.3296L36.7178 39.5V27.0574L44.5031 36.7108Z"
              fill="#15803d"
            />
          </svg>
        </div>

        {/* Title */}
        <div className="text-center">
          <h1
            className="text-4xl md:text-6xl font-bold tracking-wide"
            style={{
              fontFamily:
                "'IBM Plex Sans', -apple-system, BlinkMacSystemFont, sans-serif",
              color: revealColor,
              textShadow:
                phase === "reveal" || phase === "fadeout"
                  ? "0 0 8px #15803d, 0 0 20px #15803d, 0 2px 0 #166534"
                  : "0 0 2px #15803d, 0 2px 0 #166534",
              letterSpacing: "0.15em",
              transition: "color 0.3s ease, text-shadow 0.3s ease",
            }}
          >
            {logoGlitch}
          </h1>
          <p
            className={`mt-4 text-xs md:text-sm tracking-widest transition-opacity duration-500 ${
              phase === "matrix" ? "opacity-0" : "opacity-60"
            }`}
            style={{
              fontFamily: "monospace",
              color: "#86efac",
              letterSpacing: "0.2em",
            }}
          >
            PISTACHIO STAKED INFERENCE CONSUMER AND GATEWAY
          </p>
        </div>

        {/* Auth form — only in auth phase */}
        {phase === "auth" && (
          <AuthForm
            onAuthenticated={onAuthenticated}
            onComplete={onComplete}
            setPhase={setPhase}
          />
        )}

        {/* Loading bars — hide during auth */}
        {phase !== "auth" && (
          <div className="flex gap-2">
            {[0, 1, 2, 3, 4, 5, 6, 7].map((i) => (
              <div
                key={i}
                className="w-2 md:w-3 h-12 md:h-16 bg-green-500 rounded-sm"
                style={{
                  animation: `barPulse 0.8s ease-in-out infinite`,
                  animationDelay: `${i * 0.08}s`,
                  boxShadow: "0 0 10px #15803d, 0 0 20px #15803d",
                  opacity: phase === "fadeout" ? 0 : 1,
                  transition: "opacity 0.3s",
                }}
              />
            ))}
          </div>
        )}

        {/* Status text */}
        <StageStatus
          stage={stage}
          phase={phase}
          bootStatus={bootStatus}
          onWalletRetry={onWalletRetry}
        />
      </div>

      {/* Startup progress — absolutely positioned so it never shifts the title */}
      {(phase === "reveal" || phase === "fadeout") && (
        <div className="absolute bottom-[140px] left-1/2 -translate-x-1/2 z-10">
          <StartupSteps />
        </div>
      )}

      <IntroChrome />
    </div>
  );
}

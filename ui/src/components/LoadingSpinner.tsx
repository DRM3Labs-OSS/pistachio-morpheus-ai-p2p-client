import { useEffect, useRef, useState } from "react";
import {
  MatrixRain,
  FloatingLogos,
  PulsingText,
} from "./loadingSpinner/effects";

interface LoadingSpinnerProps {
  size?: "sm" | "md" | "lg" | "xl" | "full";
  className?: string;
  text?: string;
  showLogo?: boolean;
}

export function LoadingSpinner({
  size = "md",
  className = "",
  text = "MOR",
  showLogo = true,
}: LoadingSpinnerProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const [dimensions, setDimensions] = useState({ width: 400, height: 200 });

  useEffect(() => {
    const updateDimensions = () => {
      if (containerRef.current) {
        const rect = containerRef.current.getBoundingClientRect();
        setDimensions({ width: rect.width, height: rect.height });
      }
    };
    updateDimensions();
    window.addEventListener("resize", updateDimensions);
    return () => window.removeEventListener("resize", updateDimensions);
  }, []);

  const sizeConfig = {
    sm: { minHeight: "h-20", showMatrix: false, logoCount: 0 },
    md: { minHeight: "h-40", showMatrix: true, logoCount: 3 },
    lg: { minHeight: "h-56", showMatrix: true, logoCount: 4 },
    xl: { minHeight: "h-72", showMatrix: true, logoCount: 5 },
    full: { minHeight: "h-96", showMatrix: true, logoCount: 6 },
  };

  const config = sizeConfig[size];

  // Small size - just show fat glowing bars
  if (size === "sm") {
    return (
      <div className={`flex items-center gap-3 ${className}`}>
        <div className="flex gap-1">
          {[0, 1, 2, 3, 4].map((i) => (
            <div
              key={i}
              className="w-2 h-6 bg-green-500 rounded-sm"
              style={{
                animation: `barPulse 0.8s ease-in-out infinite`,
                animationDelay: `${i * 0.1}s`,
                boxShadow: "0 0 6px #15803d, 0 0 12px #15803d",
              }}
            />
          ))}
        </div>
        <style>{`
          @keyframes barPulse {
            0%, 100% { transform: scaleY(0.3); opacity: 0.5; }
            50% { transform: scaleY(1); opacity: 1; }
          }
        `}</style>
      </div>
    );
  }

  return (
    <div
      ref={containerRef}
      className={`relative ${config.minHeight} w-full flex items-center justify-center overflow-hidden bg-black/80 rounded-xl border border-green-900/50 ${className}`}
    >
      {config.showMatrix && dimensions.width > 0 && (
        <MatrixRain width={dimensions.width} height={dimensions.height} />
      )}

      {config.logoCount > 0 && (
        <FloatingLogos
          count={config.logoCount}
          size={size as "md" | "lg" | "xl" | "full"}
        />
      )}

      <PulsingText text={text} size={size} showLogo={showLogo} />

      {/* Scanline effect */}
      <div
        className="absolute inset-0 pointer-events-none z-20"
        style={{
          background:
            "repeating-linear-gradient(0deg, transparent, transparent 2px, rgba(0,0,0,0.15) 2px, rgba(0,0,0,0.15) 4px)",
        }}
      />

      {/* Corner accents */}
      <div className="absolute top-0 left-0 w-8 h-8 border-t-2 border-l-2 border-green-500/50 rounded-tl-xl" />
      <div className="absolute top-0 right-0 w-8 h-8 border-t-2 border-r-2 border-green-500/50 rounded-tr-xl" />
      <div className="absolute bottom-0 left-0 w-8 h-8 border-b-2 border-l-2 border-green-500/50 rounded-bl-xl" />
      <div className="absolute bottom-0 right-0 w-8 h-8 border-b-2 border-r-2 border-green-500/50 rounded-br-xl" />

      {/* Vignette */}
      <div
        className="absolute inset-0 pointer-events-none z-20"
        style={{
          background:
            "radial-gradient(ellipse at center, transparent 30%, rgba(0,0,0,0.6) 100%)",
        }}
      />

      <style>{`
        @keyframes barPulse {
          0%, 100% { transform: scaleY(0.3); opacity: 0.5; }
          50% { transform: scaleY(1); opacity: 1; }
        }
        @keyframes textPulse {
          0%, 100% { opacity: 1; transform: scale(1); }
          50% { opacity: 0.8; transform: scale(1.02); }
        }
        @keyframes logoPulse {
          0%, 100% { opacity: 1; transform: scale(1) rotate(0deg); }
          50% { opacity: 0.8; transform: scale(1.05) rotate(2deg); }
        }
        @keyframes floatLogo {
          0% { top: 100%; opacity: 0; transform: rotate(0deg); }
          10% { opacity: 0.2; }
          90% { opacity: 0.2; }
          100% { top: -20%; opacity: 0; transform: rotate(360deg); }
        }
      `}</style>
    </div>
  );
}

export function LoadingPage({ text = "LOADING" }: { text?: string }) {
  return (
    <div className="flex items-center justify-center min-h-[400px] p-6">
      <LoadingSpinner size="full" text={text} />
    </div>
  );
}

// Export a simple inline version for buttons/small contexts
export function InlineLoader({ className = "" }: { className?: string }) {
  return (
    <div className={`inline-flex gap-0.5 ${className}`}>
      {[0, 1, 2, 3].map((i) => (
        <div
          key={i}
          className="w-1.5 h-4 bg-green-400 rounded-sm"
          style={{
            animation: `barPulse 0.6s ease-in-out infinite`,
            animationDelay: `${i * 0.08}s`,
            boxShadow: "0 0 4px #15803d",
          }}
        />
      ))}
      <style>{`
        @keyframes barPulse {
          0%, 100% { transform: scaleY(0.4); opacity: 0.5; }
          50% { transform: scaleY(1); opacity: 1; }
        }
      `}</style>
    </div>
  );
}

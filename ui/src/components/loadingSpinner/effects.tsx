/** Visual effects for LoadingSpinner: matrix rain, floating logos, pulsing text. */
import { useEffect, useRef, useState } from "react";

// Matrix characters - mix of katakana, numbers, and symbols
export const MATRIX_CHARS =
  "アイウエオカキクケコサシスセソタチツテトナニヌネノハヒフヘホマミムメモヤユヨラリルレロワヲン0123456789ABCDEF<>{}[]|/\\MOR";

export function MatrixRain({
  width,
  height,
}: {
  width: number;
  height: number;
}) {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    canvas.width = width;
    canvas.height = height;

    const fontSize = 14;
    const columns = Math.floor(width / fontSize);
    const drops: number[] = Array(columns)
      .fill(0)
      .map(() => Math.random() * -50);

    const draw = () => {
      // Semi-transparent black to create fade effect
      ctx.fillStyle = "rgba(0, 0, 0, 0.05)";
      ctx.fillRect(0, 0, width, height);

      ctx.font = `${fontSize}px monospace`;

      for (let i = 0; i < drops.length; i++) {
        const char =
          MATRIX_CHARS[Math.floor(Math.random() * MATRIX_CHARS.length)];
        const x = i * fontSize;
        const y = drops[i] * fontSize;

        // Vary the green shade
        const brightness = Math.random();
        if (brightness > 0.95) {
          ctx.fillStyle = "#ffffff"; // Occasional white flash
        } else if (brightness > 0.8) {
          ctx.fillStyle = "#4ade80"; // Lighter green
        } else if (brightness > 0.5) {
          ctx.fillStyle = "#15803d"; // Standard green
        } else {
          ctx.fillStyle = "#166534"; // Darker green
        }

        ctx.fillText(char, x, y);

        // Reset drop to top with random chance
        if (y > height && Math.random() > 0.975) {
          drops[i] = 0;
        }
        drops[i]++;
      }
    };

    const interval = setInterval(draw, 45);
    return () => clearInterval(interval);
  }, [width, height]);

  return (
    <canvas
      ref={canvasRef}
      className="absolute inset-0 opacity-40"
      style={{ width, height }}
    />
  );
}

export function FloatingLogos({
  count,
  size,
}: {
  count: number;
  size: "md" | "lg" | "xl" | "full";
}) {
  const logoSizes = {
    md: "w-6 h-6",
    lg: "w-8 h-8",
    xl: "w-10 h-10",
    full: "w-12 h-12",
  };

  const logos = Array(count)
    .fill(0)
    .map((_, i) => ({
      id: i,
      left: `${10 + (i * 80) / count}%`,
      animationDelay: `${i * 0.5}s`,
      animationDuration: `${3 + Math.random() * 2}s`,
    }));

  return (
    <>
      {logos.map((logo) => (
        <img
          key={logo.id}
          src="/logos/morpheus.png"
          alt=""
          className={`absolute ${logoSizes[size]} opacity-20 pointer-events-none`}
          style={{
            left: logo.left,
            animation: `floatLogo ${logo.animationDuration} ease-in-out infinite`,
            animationDelay: logo.animationDelay,
            filter:
              "drop-shadow(0 0 8px #15803d) brightness(1.5) saturate(0) brightness(0.8) sepia(1) hue-rotate(70deg) saturate(3)",
          }}
        />
      ))}
    </>
  );
}

export function PulsingText({
  text,
  size,
  showLogo,
}: {
  text: string;
  size: "sm" | "md" | "lg" | "xl" | "full";
  showLogo: boolean;
}) {
  const [glitchText, setGlitchText] = useState(text);

  useEffect(() => {
    const glitchInterval = setInterval(() => {
      if (Math.random() > 0.7) {
        // Glitch effect - randomly replace characters
        const chars = text.split("");
        const glitched = chars.map((char) => {
          if (Math.random() > 0.8) {
            return MATRIX_CHARS[Math.floor(Math.random() * MATRIX_CHARS.length)];
          }
          return char;
        });
        setGlitchText(glitched.join(""));

        // Reset after brief moment
        setTimeout(() => setGlitchText(text), 100);
      }
    }, 200);

    return () => clearInterval(glitchInterval);
  }, [text]);

  const sizeClasses = {
    sm: "text-lg",
    md: "text-2xl",
    lg: "text-4xl",
    xl: "text-5xl",
    full: "text-6xl",
  };

  const logoSizes = {
    sm: "w-8 h-8",
    md: "w-12 h-12",
    lg: "w-20 h-20",
    xl: "w-28 h-28",
    full: "w-36 h-36",
  };

  return (
    <div className="relative z-10 flex flex-col items-center gap-4">
      {showLogo && (
        <img
          src="/logos/morpheus.png"
          alt="Morpheus"
          className={`${logoSizes[size]} object-contain`}
          style={{
            filter:
              "drop-shadow(0 0 20px #15803d) drop-shadow(0 0 40px #15803d)",
            animation: "logoPulse 2s ease-in-out infinite",
          }}
        />
      )}
      <div
        className={`font-mono font-bold ${sizeClasses[size]} tracking-wider`}
        style={{
          color: "#15803d",
          textShadow:
            "0 0 10px #15803d, 0 0 20px #15803d, 0 0 40px #15803d, 0 0 80px #15803d",
          animation: "textPulse 2s ease-in-out infinite",
        }}
      >
        {glitchText}
      </div>
      <div className="flex gap-1.5">
        {[0, 1, 2, 3, 4, 5, 6].map((i) => (
          <div
            key={i}
            className="w-2 h-10 bg-green-500 rounded-sm"
            style={{
              animation: `barPulse 1s ease-in-out infinite`,
              animationDelay: `${i * 0.08}s`,
              boxShadow: "0 0 8px #15803d, 0 0 16px #15803d",
            }}
          />
        ))}
      </div>
    </div>
  );
}

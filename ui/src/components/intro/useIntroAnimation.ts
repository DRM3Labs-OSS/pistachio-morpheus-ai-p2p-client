/** Drives the IntroScreen phase state machine + glitch/reveal animations. */
import { useEffect, useRef, useState } from "react";
import { MATRIX_CHARS } from "./MatrixRain";

export type IntroPhase = "matrix" | "glitch" | "reveal" | "auth" | "fadeout";

export type OnboardingStage =
  | "checking"
  | "wallet"
  | "attest"
  | "pass"
  | "splash"
  | "ready";

export function useIntroAnimation({
  onComplete,
  holdUntilReady,
  stage,
}: {
  onComplete: () => void;
  holdUntilReady: boolean;
  stage?: OnboardingStage;
}) {
  const [phase, setPhase] = useState<IntroPhase>("matrix");
  const [glitchOffset, setGlitchOffset] = useState({ x: 0, y: 0 });
  const [logoGlitch, setLogoGlitch] = useState("MORPHEUS AI");
  const [revealColor, setRevealColor] = useState("#ffffff");
  const [dimensions, setDimensions] = useState({
    width: window.innerWidth,
    height: window.innerHeight,
  });

  // Remove the HTML pre-splash black screen now that React has mounted
  useEffect(() => {
    const preSplash = document.getElementById("pre-splash");
    if (preSplash) preSplash.remove();
  }, []);

  useEffect(() => {
    const handleResize = () => {
      setDimensions({ width: window.innerWidth, height: window.innerHeight });
    };
    window.addEventListener("resize", handleResize);
    return () => window.removeEventListener("resize", handleResize);
  }, []);

  // Stable ref for onComplete to prevent timer restarts on re-render
  const onCompleteRef = useRef(onComplete);
  onCompleteRef.current = onComplete;

  const [animDone, setAnimDone] = useState(false);

  // Phase transitions — animation plays through reveal, then waits for data
  // Empty deps: runs ONCE on mount. Uses ref for onComplete to avoid restarting timers.
  useEffect(() => {
    const timers: ReturnType<typeof setTimeout>[] = [];

    // Matrix phase: 0-700ms (shows MORPHEUS AI)
    timers.push(setTimeout(() => setPhase("glitch"), 700));

    // Glitch phase: 700-1100ms (scrambles MORPHEUS AI)
    timers.push(setTimeout(() => setPhase("reveal"), 1100));

    // Mark animation sequence done at 1800ms — fadeout triggered by data readiness
    timers.push(setTimeout(() => setAnimDone(true), 1800));

    return () => timers.forEach(clearTimeout);
  }, []);

  // Fadeout only when animation is done AND data is ready (no black screen gap)
  useEffect(() => {
    if (animDone && !holdUntilReady) {
      setPhase("fadeout");
      const timer = setTimeout(() => onCompleteRef.current(), 800);
      return () => clearTimeout(timer);
    }
  }, [animDone, holdUntilReady]);

  // Transition body background during fadeout so unmount is seamless
  useEffect(() => {
    if (phase === "fadeout") {
      document.body.style.transition = "background-color 0.8s ease-out";
      document.body.style.backgroundColor = "#0a0a0a";
    }
  }, [stage, phase]);

  // Glitch effects during glitch phase
  useEffect(() => {
    if (phase !== "glitch") {
      setGlitchOffset({ x: 0, y: 0 });
      return;
    }

    const glitchInterval = setInterval(() => {
      setGlitchOffset({
        x: (Math.random() - 0.5) * 20,
        y: (Math.random() - 0.5) * 15,
      });

      const chars = "MORPHEUS AI".split("");
      const glitched = chars.map((char) =>
        Math.random() > 0.7
          ? MATRIX_CHARS[Math.floor(Math.random() * MATRIX_CHARS.length)]
          : char,
      );
      setLogoGlitch(glitched.join(""));
    }, 50);

    return () => clearInterval(glitchInterval);
  }, [phase]);

  // Reveal phase — glitch-flip directly from scramble to PISTACHIO
  useEffect(() => {
    if (phase !== "reveal") return;

    const target = "PISTACHIO ";
    let frame = 0;
    const totalFrames = 12;

    const flipInterval = setInterval(() => {
      frame++;
      const progress = frame / totalFrames;
      const revealed = Math.floor(progress * target.length);
      const chars = target.split("").map((ch, i) => {
        if (i < revealed) return ch;
        return MATRIX_CHARS[Math.floor(Math.random() * MATRIX_CHARS.length)];
      });
      setLogoGlitch(chars.join(""));

      if (frame < totalFrames) {
        setGlitchOffset({
          x: (Math.random() - 0.5) * (4 - progress * 4),
          y: (Math.random() - 0.5) * (3 - progress * 3),
        });
      } else {
        setLogoGlitch("PISTACHIO");
        setGlitchOffset({ x: 0, y: 0 });
        setRevealColor("#4ade80");
        clearInterval(flipInterval);
      }
    }, 40);

    return () => clearInterval(flipInterval);
  }, [phase]);

  return {
    phase,
    setPhase,
    glitchOffset,
    logoGlitch,
    revealColor,
    dimensions,
  };
}

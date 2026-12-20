/** Static framing for the IntroScreen: DRM3 footer, corner accents, vignette. */
export function IntroChrome() {
  return (
    <>
      {/* DRM3 footer */}
      <div className="absolute bottom-6 left-0 right-0 flex flex-col items-center gap-2 z-10">
        <img
          src="/logos/pistachio-icon-128.png"
          alt="Pistachio"
          className="rounded-xl"
          style={{
            width: 48,
            height: 48,
            filter: "drop-shadow(0 0 10px rgba(52, 211, 153, 0.35))",
          }}
        />
        <p
          className="text-xs tracking-[0.3em] text-green-400 font-mono font-semibold"
          style={{ textShadow: "0 0 8px rgba(34, 197, 94, 0.6)" }}
        >
          DRM3 LABS CORP.
        </p>
      </div>

      {/* Corner accents */}
      <div className="absolute top-4 left-4 w-16 h-16 border-t-2 border-l-2 border-green-500/50" />
      <div className="absolute top-4 right-4 w-16 h-16 border-t-2 border-r-2 border-green-500/50" />
      <div className="absolute bottom-4 left-4 w-16 h-16 border-b-2 border-l-2 border-green-500/50" />
      <div className="absolute bottom-4 right-4 w-16 h-16 border-b-2 border-r-2 border-green-500/50" />

      {/* Vignette */}
      <div
        className="absolute inset-0 pointer-events-none"
        style={{
          background:
            "radial-gradient(ellipse at center, transparent 30%, rgba(0,0,0,0.7) 100%)",
        }}
      />

      <style>{`
        @keyframes barPulse {
          0%, 100% { transform: scaleY(0.3); opacity: 0.5; }
          50% { transform: scaleY(1); opacity: 1; }
        }
        @keyframes stepIn {
          from { opacity: 0; transform: translateY(6px); }
          to { opacity: 1; transform: translateY(0); }
        }
      `}</style>
    </>
  );
}

import type { ReactNode } from "react";

export function SetupScreen({ version, children }: {
  version?: string;
  children: ReactNode;
}) {
  return (
    <main
      aria-label="Pistachio setup"
      tabIndex={0}
      className="fixed inset-0 overflow-y-auto overscroll-contain bg-black"
    >
      <div className="flex min-h-full flex-col px-4 pt-8">
        <div className="mx-auto my-auto w-full min-w-0 max-w-lg shrink-0 text-center [overflow-wrap:anywhere]">
          <img
            src="/logos/pistachio-icon-256.png"
            alt="Pistachio"
            className="mx-auto mb-8 h-16 w-16 rounded-2xl"
            style={{ filter: "drop-shadow(0 0 14px rgba(52,211,153,0.35))" }}
          />
          {children}
        </div>
        <footer className="shrink-0 py-4 text-center font-mono text-sm text-stone-400">
          PISTACHIO {version ? `v${version}` : ""} · DRM3 LABS CORP.
        </footer>
      </div>
    </main>
  );
}

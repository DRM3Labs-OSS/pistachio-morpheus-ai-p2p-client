import { useState, useEffect } from "react";
import {
  compareVersions,
  triggerUpdateCheck,
  useLatestVersion,
} from "../hooks/useLatestVersion";

interface UpdateBannerProps {
  currentVersion: string;
}

/**
 * Slim, persistent banner shown across page reloads when a newer Pistachio
 * release is available. Click anywhere on the body to open the full modal.
 * Dismissal is keyed to the available version, so a new release re-prompts.
 */
export default function UpdateBanner({ currentVersion }: UpdateBannerProps) {
  const { latestVersion } = useLatestVersion();
  const [, force] = useState(0);

  const updateAvailable =
    !!latestVersion && compareVersions(currentVersion, latestVersion) < 0;

  const dismissKey = latestVersion
    ? `update-banner-dismissed-${latestVersion}`
    : null;
  const dismissed =
    dismissKey &&
    typeof localStorage !== "undefined" &&
    localStorage.getItem(dismissKey) === "1";

  // Re-render when a different version becomes available so the dismiss key
  // re-evaluates against the new value.
  useEffect(() => {
    force((n) => n + 1);
  }, [latestVersion]);

  if (!updateAvailable || dismissed) return null;

  const handleDismiss = (e: React.MouseEvent) => {
    e.stopPropagation();
    if (dismissKey && typeof localStorage !== "undefined") {
      localStorage.setItem(dismissKey, "1");
    }
    force((n) => n + 1);
  };

  return (
    <button
      type="button"
      onClick={triggerUpdateCheck}
      className="w-full text-left border-b border-green-900/50 px-4 py-2 text-sm hover:bg-green-950/20 transition-colors group"
      style={{
        background:
          "linear-gradient(90deg, rgba(0,30,10,0.85) 0%, rgba(0,50,15,0.65) 50%, rgba(0,30,10,0.85) 100%)",
      }}
      aria-label={`Update available: v${latestVersion}. Click for details.`}
    >
      <div className="max-w-7xl mx-auto flex items-center gap-3">
        <span className="text-green-400 font-mono text-xs tracking-widest animate-pulse">
          UPDATE
        </span>
        <span className="text-green-400/70 font-mono text-xs">|</span>
        <span className="text-green-200/90 text-xs">
          Pistachio v{latestVersion} available. You're on v{currentVersion}.
        </span>
        <span className="flex-1" />
        <span className="text-green-300 font-mono text-xs border border-green-800 group-hover:border-green-500 px-3 py-1 rounded transition-colors">
          Details
        </span>
        <span
          onClick={handleDismiss}
          role="button"
          tabIndex={0}
          onKeyDown={(e) => {
            if (e.key === "Enter" || e.key === " ")
              handleDismiss(e as unknown as React.MouseEvent);
          }}
          className="text-stone-500 hover:text-stone-300 px-2 py-1 rounded text-xs cursor-pointer"
          aria-label="Dismiss update notification"
        >
          &times;
        </span>
      </div>
    </button>
  );
}

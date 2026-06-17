import { useEffect, useMemo, useState } from "react";
import { compareVersions, useLatestVersion } from "../hooks/useLatestVersion";
import { isTauri, installTauriUpdate } from "../lib/tauriUpdater";
import {
  updateApi,
  type InstallMethod,
  type UpdateContext,
} from "../api/client/update";
import {
  FALLBACK_CMD,
  type InstallState,
} from "./updateModal/helpers";
import { UpToDateModal } from "./updateModal/UpToDateModal";
import { InstallStatus } from "./updateModal/InstallStatus";

interface UpdateModalProps {
  currentVersion: string;
}

export default function UpdateModal({ currentVersion }: UpdateModalProps) {
  const { latestVersion, checking, error, refetch } = useLatestVersion();
  const [dismissed, setDismissed] = useState(false);
  const [forceShow, setForceShow] = useState(false);
  const [install, setInstall] = useState<InstallState>({ kind: "idle" });
  const [ctx, setCtx] = useState<UpdateContext | null>(null);

  const tauri = useMemo(() => isTauri(), []);

  // Detect install method on mount (skip when in Tauri — irrelevant there).
  useEffect(() => {
    if (tauri) return;
    let cancelled = false;
    void updateApi.getContext().then((res) => {
      if (cancelled) return;
      if (res.ok && res.data) setCtx(res.data);
    });
    return () => {
      cancelled = true;
    };
  }, [tauri]);

  useEffect(() => {
    const handler = () => {
      setDismissed(false);
      setForceShow(true);
      setInstall({ kind: "idle" });
      void refetch();
    };
    window.addEventListener("pistachio:check-for-updates", handler);
    return () =>
      window.removeEventListener("pistachio:check-for-updates", handler);
  }, [refetch]);

  // Auto-close the up-to-date toast after a few seconds (only when manually triggered).
  useEffect(() => {
    if (!forceShow) return;
    if (latestVersion && compareVersions(currentVersion, latestVersion) >= 0) {
      const t = setTimeout(() => setForceShow(false), 4000);
      return () => clearTimeout(t);
    }
  }, [forceShow, latestVersion, currentVersion]);

  const dismissKey = latestVersion
    ? `update-modal-dismissed-${latestVersion}`
    : null;
  const persistedDismissed =
    dismissKey &&
    typeof localStorage !== "undefined" &&
    localStorage.getItem(dismissKey) === "1";

  const updateAvailable =
    !!latestVersion && compareVersions(currentVersion, latestVersion) < 0;

  if (!forceShow) {
    if (!updateAvailable) return null;
    if (dismissed || persistedDismissed) return null;
  }

  const installInProgress =
    install.kind === "installing" ||
    install.kind === "installing-cli" ||
    install.kind === "restarting";

  const handleDismiss = () => {
    if (installInProgress) return;
    setDismissed(true);
    setForceShow(false);
    if (dismissKey && typeof localStorage !== "undefined") {
      localStorage.setItem(dismissKey, "1");
    }
  };

  const handleTauriInstall = async () => {
    setInstall({ kind: "installing", progress: { downloaded: 0 } });
    try {
      await installTauriUpdate((p) => {
        setInstall({ kind: "installing", progress: p });
      });
      setInstall({ kind: "restarting" });
    } catch (e) {
      setInstall({
        kind: "failed",
        message: e instanceof Error ? e.message : "Install failed",
      });
    }
  };

  const handleCliInstall = async () => {
    setInstall({ kind: "installing-cli" });
    const res = await updateApi.install();
    if (res.ok && res.data) {
      const out = (res.data.stdout || "").trim() || "Update complete.";
      setInstall({ kind: "cli-done", output: out });
    } else {
      setInstall({ kind: "failed", message: res.error || "Install failed" });
    }
  };

  // Forced-open with no actionable update: compact status modal.
  if (forceShow && !updateAvailable) {
    return (
      <UpToDateModal
        checking={checking}
        error={error}
        currentVersion={currentVersion}
        onClose={() => setForceShow(false)}
      />
    );
  }

  const installing = install.kind === "installing";
  const restarting = install.kind === "restarting";
  const installingCli = install.kind === "installing-cli";
  const cliDone = install.kind === "cli-done";
  const failed = install.kind === "failed";
  const progressPct =
    install.kind === "installing" && install.progress.contentLength
      ? Math.min(
          100,
          (install.progress.downloaded / install.progress.contentLength) * 100,
        )
      : null;

  // Decide what install action to offer this user. Tauri wins; otherwise the
  // server's detected method drives the button.
  const cliMethod: InstallMethod | null = tauri ? null : (ctx?.method ?? null);
  const cliCanInstall = !!ctx?.supports_in_app_install;
  const manualCommand = ctx?.manual_command ?? FALLBACK_CMD;
  const showManualCommand = !tauri && (!cliCanInstall || failed);

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-sm">
      <div className="bg-stone-900 border border-stone-700 rounded-xl p-6 max-w-sm mx-4 shadow-2xl">
        <div className="flex items-center gap-3 mb-3">
          <div className="w-10 h-10 rounded-lg bg-green-900/50 border border-green-800/50 flex items-center justify-center">
            <svg
              className="w-5 h-5 text-green-400"
              fill="none"
              viewBox="0 0 24 24"
              strokeWidth={2}
              stroke="currentColor"
            >
              <path
                strokeLinecap="round"
                strokeLinejoin="round"
                d="M3 16.5v2.25A2.25 2.25 0 005.25 21h13.5A2.25 2.25 0 0021 18.75V16.5M16.5 12L12 16.5m0 0L7.5 12m4.5 4.5V3"
              />
            </svg>
          </div>
          <div>
            <h3 className="text-white text-base font-semibold">
              Update Available
            </h3>
            <p className="text-stone-500 text-xs">
              v{currentVersion} &rarr; v{latestVersion}
            </p>
          </div>
        </div>

        <p className="text-stone-400 text-sm mb-4">
          A new version of Pistachio is available with improvements and fixes.
        </p>

        <InstallStatus
          install={install}
          progressPct={progressPct}
          showManualCommand={showManualCommand}
          cliDone={cliDone}
          cliMethod={cliMethod}
          manualCommand={manualCommand}
        />

        <div className="flex gap-2">
          <button
            onClick={handleDismiss}
            disabled={installInProgress}
            className="flex-1 px-4 py-2.5 bg-stone-800 text-stone-400 rounded-lg text-sm hover:bg-stone-700 hover:text-stone-300 transition-colors border border-stone-700/50 disabled:opacity-50 disabled:cursor-not-allowed"
          >
            {cliDone ? "Close" : "Later"}
          </button>
          {tauri && !failed && !cliDone && (
            <button
              onClick={handleTauriInstall}
              disabled={installInProgress}
              className="flex-1 px-4 py-2.5 bg-green-600 text-white rounded-lg text-sm text-center hover:bg-green-500 transition-colors font-medium disabled:opacity-60 disabled:cursor-wait"
            >
              {installing
                ? "Installing"
                : restarting
                  ? "Restarting"
                  : "Install & Restart"}
            </button>
          )}
          {!tauri && cliCanInstall && !failed && !cliDone && (
            <button
              onClick={handleCliInstall}
              disabled={installInProgress}
              className="flex-1 px-4 py-2.5 bg-green-600 text-white rounded-lg text-sm text-center hover:bg-green-500 transition-colors font-medium disabled:opacity-60 disabled:cursor-wait"
            >
              {installingCli ? "Upgrading" : "Update with Brew"}
            </button>
          )}
          {!tauri && !cliCanInstall && !cliDone && (
            <a
              href="https://drm3.network"
              target="_blank"
              rel="noopener noreferrer"
              className="flex-1 px-4 py-2.5 bg-green-600 text-white rounded-lg text-sm text-center hover:bg-green-500 transition-colors font-medium"
            >
              Learn More
            </a>
          )}
        </div>
      </div>
    </div>
  );
}

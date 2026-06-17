/** Install-progress / result status blocks for UpdateModal. */
import type { InstallMethod } from "../../api/client/update";
import { formatBytes, type InstallState } from "./helpers";

interface Props {
  install: InstallState;
  progressPct: number | null;
  showManualCommand: boolean;
  cliDone: boolean;
  cliMethod: InstallMethod | null;
  manualCommand: string;
}

export function InstallStatus({
  install,
  progressPct,
  showManualCommand,
  cliDone,
  cliMethod,
  manualCommand,
}: Props) {
  return (
    <>
      {install.kind === "installing" && (
        <div className="bg-stone-800 rounded-lg p-3 mb-4 border border-green-800/50">
          <div className="flex items-center justify-between mb-2">
            <p className="text-green-400 text-xs font-mono uppercase tracking-wider">
              Downloading
            </p>
            <p className="text-stone-400 text-xs font-mono">
              {formatBytes(install.progress.downloaded)}
              {install.progress.contentLength
                ? ` / ${formatBytes(install.progress.contentLength)}`
                : ""}
            </p>
          </div>
          <div className="h-1.5 bg-stone-900 rounded overflow-hidden">
            <div
              className="h-full bg-green-500 transition-all"
              style={{
                width: progressPct !== null ? `${progressPct}%` : "40%",
              }}
            />
          </div>
        </div>
      )}

      {install.kind === "installing-cli" && (
        <div className="bg-stone-800 rounded-lg p-3 mb-4 border border-green-800/50">
          <p className="text-green-400 text-xs font-mono uppercase tracking-wider">
            Running brew upgrade
          </p>
          <p className="text-stone-400 text-xs mt-1">
            This can take a minute. Don't close the window.
          </p>
        </div>
      )}

      {install.kind === "restarting" && (
        <div className="bg-stone-800 rounded-lg p-3 mb-4 border border-green-800/50">
          <p className="text-green-400 text-xs font-mono uppercase tracking-wider">
            Restarting Pistachio
          </p>
          <p className="text-stone-400 text-xs mt-1">
            The app will relaunch on the new version momentarily.
          </p>
        </div>
      )}

      {install.kind === "cli-done" && (
        <div className="bg-stone-800 rounded-lg p-3 mb-4 border border-green-800/50">
          <p className="text-green-400 text-xs font-mono uppercase tracking-wider mb-1">
            Update installed
          </p>
          <p className="text-stone-300 text-xs mb-2">
            Restart Pistachio to run the new version.
          </p>
          <pre className="text-stone-400 text-[10px] font-mono whitespace-pre-wrap max-h-24 overflow-auto">
            {install.output}
          </pre>
        </div>
      )}

      {install.kind === "failed" && (
        <div className="bg-red-950/40 rounded-lg p-3 mb-4 border border-red-900/50">
          <p className="text-red-400 text-xs font-mono uppercase tracking-wider mb-1">
            Auto-install failed
          </p>
          <p className="text-stone-300 text-xs">{install.message}</p>
          <p className="text-stone-500 text-xs mt-2">
            Use the command below as a fallback.
          </p>
        </div>
      )}

      {showManualCommand && !cliDone && (
        <div className="bg-stone-800 rounded-lg p-3 mb-4 border border-stone-700/50">
          <p className="text-stone-500 text-[10px] uppercase tracking-wider mb-1">
            {cliMethod === "brew" ? "Update via brew" : "Install"}
          </p>
          <code className="text-green-400 text-xs break-all leading-relaxed">
            {manualCommand}
          </code>
        </div>
      )}
    </>
  );
}

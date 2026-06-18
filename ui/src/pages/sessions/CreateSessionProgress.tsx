/**
 * CreateSessionProgress — one modal, one source of truth for the whole
 * "new session" flow. Replaces the toast-only pattern where the modal
 * closed before the async work finished and a detached toast competed
 * with a silent background refresh loop.
 *
 * Stages:
 *   submitting → tx is being sent and mined on Base (Rust waits for receipt)
 *   syncing    → tx confirmed, waiting for chain to index the session
 *   ready      → session visible in /api/sessions, usable for inference
 *   error      → anything went wrong along the way
 *
 * The progress display only reflects state we've directly observed.
 * We never claim success before we see the session in the sessions list.
 */
import { useEffect, useRef, useState } from "react";
import { useCopyToast, CopyToast } from "../../components/CopyToast";
import { Stage, fmtElapsed, BASESCAN_TX_PREFIX } from "./CreateSessionStage";

interface CreateSessionProgressProps {
  step: "submitting" | "syncing" | "warming" | "ready" | "error";
  modelName: string;
  stakeMor: number;
  txHash?: string;
  errorMessage?: string;
  syncElapsedSec?: number;
  onClose: () => void;
}

export function CreateSessionProgress({
  step,
  modelName,
  stakeMor,
  txHash,
  errorMessage,
  syncElapsedSec,
  onClose,
}: CreateSessionProgressProps) {
  const canClose = step === "ready" || step === "error";
  const heading =
    step === "submitting"
      ? "Opening session"
      : step === "syncing"
        ? "Confirming session"
        : step === "warming"
          ? "Warming up provider"
          : step === "ready"
            ? "Session ready"
            : "Session failed";

  const startRef = useRef(Date.now());
  const [elapsed, setElapsed] = useState(0);
  useEffect(() => {
    if (step === "ready" || step === "error") return;
    const iv = setInterval(
      () => setElapsed(Math.floor((Date.now() - startRef.current) / 1000)),
      1000,
    );
    return () => clearInterval(iv);
  }, [step]);

  useEffect(() => {
    if (step === "ready" || step === "error") {
      setElapsed(Math.floor((Date.now() - startRef.current) / 1000));
    }
  }, [step]);

  const buildLog = () => {
    const lines: string[] = [];
    lines.push(`Session: ${modelName} for ${stakeMor} MOR`);
    lines.push(`Total time: ${fmtElapsed(elapsed)}`);
    if (txHash) lines.push(`TX: ${BASESCAN_TX_PREFIX}${txHash}`);
    lines.push(`Status: ${step}`);
    if (syncElapsedSec != null) lines.push(`Chain sync: ${syncElapsedSec}s`);
    if (errorMessage) lines.push(`Error: ${errorMessage}`);
    return lines.join("\n");
  };

  const {
    copy: toastCopy,
    visible: toastVisible,
    label: toastLabel,
  } = useCopyToast();
  const copyLog = () => {
    toastCopy(buildLog(), "Log copied to clipboard");
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 backdrop-blur-sm"
      onClick={(e) => {
        if (canClose && e.target === e.currentTarget) onClose();
      }}
    >
      <div className="bg-stone-900 border border-stone-600 rounded-2xl shadow-2xl w-full max-w-md mx-4 overflow-hidden">
        <div className="flex items-center justify-between px-6 py-4 border-b border-stone-700">
          <div>
            <h2 className="text-lg font-semibold text-white">{heading}</h2>
            <p className="text-xs text-stone-500 mt-0.5">
              {modelName} for {stakeMor} MOR
            </p>
          </div>
          <div className="flex items-center gap-3">
            <span className="text-xs font-mono text-stone-400">
              {fmtElapsed(elapsed)}
            </span>
            {canClose && (
              <button
                onClick={onClose}
                className="text-stone-500 hover:text-white transition-colors p-1"
              >
                <svg
                  className="w-5 h-5"
                  fill="currentColor"
                  viewBox="0 0 20 20"
                >
                  <path
                    fillRule="evenodd"
                    d="M4.293 4.293a1 1 0 011.414 0L10 8.586l4.293-4.293a1 1 0 111.414 1.414L11.414 10l4.293 4.293a1 1 0 01-1.414 1.414L10 11.414l-4.293 4.293a1 1 0 01-1.414-1.414L8.586 10 4.293 5.707a1 1 0 010-1.414z"
                    clipRule="evenodd"
                  />
                </svg>
              </button>
            )}
          </div>
        </div>

        <div className="px-6 py-5 space-y-3">
          <Stage
            label="Submit transaction"
            state={
              step === "submitting"
                ? "active"
                : step === "error" && !txHash
                  ? "failed"
                  : "done"
            }
            detail={
              step === "submitting"
                ? "Signing and broadcasting to Base"
                : txHash
                  ? `Mined on Base`
                  : undefined
            }
          />
          <Stage
            label="Index in chain"
            state={
              step === "submitting"
                ? "pending"
                : step === "syncing"
                  ? "active"
                  : step === "error" && txHash
                    ? "failed"
                    : step === "warming" || step === "ready"
                      ? "done"
                      : "pending"
            }
            detail={
              step === "syncing"
                ? `Waiting for cache to see the session${syncElapsedSec != null ? ` (${syncElapsedSec}s)` : ""}`
                : step === "warming" || step === "ready"
                  ? "Session visible in /api/sessions"
                  : undefined
            }
          />
          <Stage
            label="Ready for inference"
            state={
              step === "warming"
                ? "active"
                : step === "ready"
                  ? "done"
                  : "pending"
            }
            detail={
              step === "warming"
                ? "Verifying provider connection..."
                : step === "ready"
                  ? "Use this session on the Chat or API page"
                  : undefined
            }
          />

          {txHash && (
            <div className="pt-2 text-xs font-mono">
              <a
                href={`${BASESCAN_TX_PREFIX}${txHash}`}
                target="_blank"
                rel="noopener noreferrer"
                className="text-blue-400 hover:text-blue-300 break-all"
              >
                {txHash.slice(0, 10)}...{txHash.slice(-8)} on BaseScan
              </a>
            </div>
          )}

          {step === "error" && errorMessage && (
            <div className="mt-2 px-3 py-2 bg-red-500/10 border border-red-500/40 text-sm text-red-300">
              {errorMessage}
            </div>
          )}

          {step === "syncing" &&
            syncElapsedSec != null &&
            syncElapsedSec > 60 && (
              <div className="mt-2 px-3 py-2 bg-amber-500/10 border border-amber-500/30 text-xs text-amber-300">
                Taking longer than usual. The transaction is confirmed on chain.
                You can close this and check the Sessions list shortly.
              </div>
            )}
        </div>

        <div className="px-6 py-4 border-t border-stone-700 bg-stone-800/50 flex justify-end gap-2">
          <button
            onClick={copyLog}
            className="px-3 py-2 text-xs text-stone-400 hover:text-stone-200 border border-stone-600 hover:border-stone-500 transition-colors"
          >
            Copy Log
          </button>
          {step === "syncing" &&
            syncElapsedSec != null &&
            syncElapsedSec > 60 && (
              <button
                onClick={onClose}
                className="px-4 py-2 text-sm text-stone-300 hover:text-white border border-stone-600 hover:border-stone-400 transition-colors"
              >
                Close, keep syncing
              </button>
            )}
          {canClose && (
            <button
              onClick={onClose}
              className={`px-4 py-2 text-sm font-medium transition-colors ${
                step === "ready"
                  ? "bg-green-600 hover:bg-green-500 text-white"
                  : "bg-stone-700 hover:bg-stone-600 text-white"
              }`}
            >
              {step === "ready" ? "Done" : "Close"}
            </button>
          )}
        </div>
      </div>
      <CopyToast visible={toastVisible} label={toastLabel} />
    </div>
  );
}

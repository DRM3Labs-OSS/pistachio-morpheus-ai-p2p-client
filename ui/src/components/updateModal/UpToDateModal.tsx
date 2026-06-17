/** Compact "up to date / checking / failed" status modal for UpdateModal. */
export function UpToDateModal({
  checking,
  error,
  currentVersion,
  onClose,
}: {
  checking: boolean;
  error: string | null;
  currentVersion: string;
  onClose: () => void;
}) {
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-sm">
      <div className="bg-stone-900 border border-stone-700 rounded-xl p-6 max-w-sm mx-4 shadow-2xl">
        <div className="flex items-center gap-3 mb-3">
          <div className="w-10 h-10 rounded-lg bg-stone-800 border border-stone-700 flex items-center justify-center">
            <svg
              className="w-5 h-5 text-stone-400"
              fill="none"
              viewBox="0 0 24 24"
              strokeWidth={2}
              stroke="currentColor"
            >
              <path
                strokeLinecap="round"
                strokeLinejoin="round"
                d="M9 12.75L11.25 15 15 9.75M21 12a9 9 0 11-18 0 9 9 0 0118 0z"
              />
            </svg>
          </div>
          <div>
            <h3 className="text-white text-base font-semibold">
              {checking
                ? "Checking for updates"
                : error
                  ? "Update check failed"
                  : "Up to date"}
            </h3>
            <p className="text-stone-500 text-xs">
              {checking
                ? `Current: v${currentVersion}`
                : error || `You're on v${currentVersion}, the latest release.`}
            </p>
          </div>
        </div>
        <div className="flex gap-2">
          <button
            onClick={onClose}
            className="flex-1 px-4 py-2.5 bg-stone-800 text-stone-300 rounded-lg text-sm hover:bg-stone-700 transition-colors border border-stone-700/50"
          >
            Close
          </button>
        </div>
      </div>
    </div>
  );
}

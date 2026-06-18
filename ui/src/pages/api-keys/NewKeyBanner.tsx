import type { ApiKey } from "./types";

interface NewKeyBannerProps {
  apiKey: ApiKey;
  onCopy: (key: string) => void;
  onDismiss: () => void;
}

/** One-time banner shown right after a key is created. */
export function NewKeyBanner({ apiKey, onCopy, onDismiss }: NewKeyBannerProps) {
  return (
    <div className="bg-green-950/30 border-2 border-green-500/50 p-4">
      <div className="text-[10px] uppercase tracking-wider text-green-400 font-semibold mb-2">
        Gateway API Key Created. Save This Now
      </div>
      <div className="flex items-center gap-3">
        <code className="flex-1 min-w-0 bg-stone-950 px-3 py-2 text-green-400 font-mono text-sm border border-stone-700/50 select-all break-all">
          {apiKey.key}
        </code>
        <button
          onClick={() => onCopy(apiKey.key)}
          className="px-4 py-2 bg-green-600 hover:bg-green-500 text-white text-sm font-semibold transition-colors"
        >
          Copy
        </button>
      </div>
      <div className="flex items-center justify-between mt-2">
        <p className="text-stone-500 text-xs">
          This gateway API key cannot be retrieved again.
        </p>
        <button
          onClick={onDismiss}
          className="text-stone-500 hover:text-stone-300 text-xs"
        >
          Dismiss
        </button>
      </div>
    </div>
  );
}

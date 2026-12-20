import { useEffect, useState } from "react";

export function UpdateNotice({ onDismiss }: { onDismiss: () => void }) {
  return (
    <aside
      role="status"
      aria-label="Dashboard update"
      className="fixed bottom-4 right-4 z-[100] w-[calc(100%-2rem)] max-w-sm rounded-2xl border border-green-400/25 bg-stone-950 p-5 text-stone-100 shadow-2xl shadow-black/60"
    >
      <div className="mb-2 flex items-center gap-2 text-xs font-semibold uppercase tracking-widest text-green-400">
        <span className="size-2 rounded-full bg-green-400" aria-hidden="true" />
        Pistachio
      </div>
      <h2 className="text-lg font-semibold">Dashboard update available</h2>
      <p className="mt-1 text-sm leading-5 text-stone-300">
        Finish your current chat and save any drafts before reloading.
      </p>
      <div className="mt-4 flex justify-end gap-2 text-sm font-medium">
        <button
          type="button"
          className="rounded-lg px-4 py-2 text-stone-300 hover:bg-stone-800 focus-visible:outline-green-400"
          onClick={onDismiss}
        >
          Later
        </button>
        <button
          type="button"
          className="rounded-lg bg-green-400 px-4 py-2 text-stone-950 hover:bg-green-300 focus-visible:outline-white"
          onClick={() => window.location.reload()}
        >
          Reload
        </button>
      </div>
    </aside>
  );
}

export function entryAsset(html: string) {
  return html.match(/<script\b[^>]*\bsrc=["'](\/assets\/index-[\w-]+\.js)["']/i)?.[1];
}

// Check the local server only. A changed Vite entry means this tab is stale.
export function DashboardUpdates() {
  const [available, setAvailable] = useState(false);
  const [dismissed, setDismissed] = useState(false);
  useEffect(() => {
    const current = entryAsset(document.head.innerHTML);
    if (!current || dismissed || available) return;
    const controller = new AbortController();
    let lastCheck = Date.now();
    async function check() {
      if (document.hidden || Date.now() - lastCheck < 60_000) return;
      lastCheck = Date.now();
      try {
        const response = await fetch("/", {
          cache: "no-store",
          redirect: "error",
          signal: controller.signal,
        });
        if (!response.ok) return;
        const next = entryAsset(await response.text());
        if (next && next !== current) setAvailable(true);
      } catch {
        // Offline and restarting gateways cannot confirm a new build.
      }
    }
    const timer = window.setInterval(check, 300_000);
    document.addEventListener("visibilitychange", check);
    return () => {
      controller.abort();
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", check);
    };
  }, [available, dismissed]);
  return available && !dismissed ? (
    <UpdateNotice onDismiss={() => setDismissed(true)} />
  ) : null;
}

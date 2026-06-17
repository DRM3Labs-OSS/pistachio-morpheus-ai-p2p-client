import { useEffect, useState } from "react";

export function compareVersions(a: string, b: string): number {
  const pa = a.replace(/^v/, "").split(".").map(Number);
  const pb = b.replace(/^v/, "").split(".").map(Number);
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
    const va = pa[i] || 0;
    const vb = pb[i] || 0;
    if (va < vb) return -1;
    if (va > vb) return 1;
  }
  return 0;
}

export interface LatestVersionState {
  latestVersion: string | null;
  checking: boolean;
  error: string | null;
  refetch: () => Promise<string | null>;
}

// Module-level cache so Banner + Modal share one network call per session.
let cachedLatest: string | null = null;
let inflight: Promise<string | null> | null = null;
const subscribers = new Set<(v: string | null) => void>();

async function fetchLatest(): Promise<string | null> {
  if (inflight) return inflight;
  inflight = (async () => {
    try {
      const resp = await fetch(
        "https://api.github.com/repos/DRM3Labs/drm3-releases/releases?per_page=10",
        { headers: { Accept: "application/vnd.github+json" } },
      );
      if (!resp.ok) throw new Error(`GitHub returned ${resp.status}`);
      const releases = (await resp.json()) as Array<{ tag_name: string }>;
      const latest =
        releases
          .map((r) => r.tag_name)
          .filter((t) => t.startsWith("pistachio-v"))
          .map((t) => t.replace("pistachio-v", ""))
          .sort((a, b) => compareVersions(b, a))[0] ?? null;
      cachedLatest = latest;
      subscribers.forEach((fn) => fn(latest));
      return latest;
    } finally {
      inflight = null;
    }
  })();
  return inflight;
}

export function useLatestVersion(): LatestVersionState {
  const [latestVersion, setLatestVersion] = useState<string | null>(
    cachedLatest,
  );
  const [checking, setChecking] = useState(cachedLatest === null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const sub = (v: string | null) => setLatestVersion(v);
    subscribers.add(sub);
    return () => {
      subscribers.delete(sub);
    };
  }, []);

  const refetch = async (): Promise<string | null> => {
    setChecking(true);
    setError(null);
    try {
      // Force a fresh call, bypassing the in-flight dedup.
      inflight = null;
      const v = await fetchLatest();
      return v;
    } catch (e) {
      setError(e instanceof Error ? e.message : "Network error");
      return null;
    } finally {
      setChecking(false);
    }
  };

  useEffect(() => {
    if (cachedLatest !== null) {
      setChecking(false);
      return;
    }
    let mounted = true;
    (async () => {
      try {
        await fetchLatest();
      } catch (e) {
        if (mounted) setError(e instanceof Error ? e.message : "Network error");
      } finally {
        if (mounted) setChecking(false);
      }
    })();
    return () => {
      mounted = false;
    };
  }, []);

  return { latestVersion, checking, error, refetch };
}

export function triggerUpdateCheck() {
  window.dispatchEvent(
    new CustomEvent("pistachio:check-for-updates", {
      detail: { source: "manual" },
    }),
  );
}

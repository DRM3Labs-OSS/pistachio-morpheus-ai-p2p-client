import { useEffect, useState } from "react";

interface StartupStep {
  name: string;
  status: "pending" | "running" | "done" | "failed";
  detail?: string;
  duration_ms?: number;
}

export function StartupSteps() {
  const [steps, setSteps] = useState<StartupStep[]>([]);
  const [visibleCount, setVisibleCount] = useState(0);

  useEffect(() => {
    const poll = async () => {
      try {
        const res = await fetch("/inference/api/startup");
        if (res.ok) {
          const data = await res.json();
          setSteps(data.steps || []);
        }
      } catch {}
    };
    poll();
    const iv = setInterval(poll, 500);
    return () => clearInterval(iv);
  }, []);

  useEffect(() => {
    if (visibleCount >= steps.length) return;
    const timer = setTimeout(() => setVisibleCount((c) => c + 1), 280);
    return () => clearTimeout(timer);
  }, [steps.length, visibleCount]);

  if (steps.length === 0 || visibleCount === 0) return null;

  const icon = (status: string) => {
    switch (status) {
      case "done":
        return "✓";
      case "failed":
        return "✗";
      case "running":
        return "●";
      default:
        return "○";
    }
  };

  const color = (status: string) => {
    switch (status) {
      case "done":
        return "#4ade80";
      case "failed":
        return "#f87171";
      case "running":
        return "#fbbf24";
      default:
        return "#57534e";
    }
  };

  return (
    <div
      className="flex items-center gap-4 rounded-full px-5 py-2 font-mono"
      style={{
        background: "rgba(0, 0, 0, 0.65)",
        backdropFilter: "blur(8px)",
        border: "1px solid rgba(34, 197, 94, 0.15)",
        fontSize: 11,
      }}
    >
      {steps.slice(0, visibleCount).map((s) => (
        <span
          key={s.name}
          className="flex items-center gap-1.5 whitespace-nowrap"
          style={{ animation: "stepIn 0.3s ease-out both" }}
        >
          <span style={{ color: color(s.status), fontSize: 10 }}>
            {icon(s.status)}
          </span>
          <span
            style={{
              color:
                s.status === "done"
                  ? "#a8a29e"
                  : s.status === "running"
                    ? "#fbbf24"
                    : "#57534e",
            }}
          >
            {s.name}
          </span>
        </span>
      ))}
    </div>
  );
}

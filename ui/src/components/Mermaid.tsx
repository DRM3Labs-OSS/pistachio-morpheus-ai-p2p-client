import { useEffect, useRef, useState } from "react";
import mermaid from "mermaid";

mermaid.initialize({
  startOnLoad: false,
  theme: "dark",
  themeVariables: {
    primaryColor: "#22c55e",
    primaryBorderColor: "#16a34a",
    primaryTextColor: "#fafaf9",
    lineColor: "#a8a29e",
    secondaryColor: "#292524",
    tertiaryColor: "#1c1917",
    background: "#1c1917",
    mainBkg: "#292524",
    nodeBorder: "#78716c",
    clusterBkg: "#1c1917",
    clusterBorder: "#57534e",
    titleColor: "#e7e5e4",
    edgeLabelBackground: "#292524",
    textColor: "#e7e5e4",
    noteBkgColor: "#292524",
    noteTextColor: "#d6d3d1",
    noteBorderColor: "#57534e",
    actorTextColor: "#fafaf9",
    actorBkg: "#292524",
    actorBorder: "#78716c",
    signalColor: "#a8a29e",
    signalTextColor: "#e7e5e4",
    labelTextColor: "#e7e5e4",
  },
  flowchart: { curve: "monotoneX", padding: 20 },
  sequence: { actorMargin: 50, messageMargin: 40, noteMargin: 10 },
});

export function Mermaid({ chart, id }: { chart: string; id: string }) {
  const containerRef = useRef<HTMLDivElement>(null);
  const [error, setError] = useState(false);

  useEffect(() => {
    let cancelled = false;
    const uid = `mmd-${id}-${Math.random().toString(36).slice(2, 8)}`;
    (async () => {
      try {
        const { svg } = await mermaid.render(uid, chart);
        if (!cancelled && containerRef.current) {
          containerRef.current.innerHTML = svg;
        }
      } catch (e) {
        console.error("Mermaid render error:", e);
        document.getElementById(uid)?.remove();
        document.getElementById(`d${uid}`)?.remove();
        if (!cancelled) setError(true);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [chart, id]);

  if (error) {
    return (
      <pre className="text-xs text-stone-400 overflow-x-auto py-3 px-2 whitespace-pre-wrap">
        {chart}
      </pre>
    );
  }

  return <div ref={containerRef} className="overflow-x-auto py-4" />;
}

import { useEffect, useState } from "react";

/** Live elapsed time counter for streaming messages */
export function ElapsedTimer({ startedAt }: { startedAt?: number }) {
  const [elapsed, setElapsed] = useState(0);
  useEffect(() => {
    if (!startedAt) return;
    const tick = () => setElapsed(Date.now() - startedAt);
    tick();
    const id = setInterval(tick, 100);
    return () => clearInterval(id);
  }, [startedAt]);
  if (!startedAt) return null;
  return (
    <span className="text-stone-500 font-mono text-xs">
      {(elapsed / 1000).toFixed(1)}s
    </span>
  );
}

/** Syntax-highlighted JSON renderer */
export function SyntaxHighlightedJson({ data }: { data: unknown }) {
  if (!data) return null;
  // Escape HTML metacharacters BEFORE the span-wrapping regexes. JSON.stringify
  // escapes " and \ but not < > /, so angle-bracket content inside a string
  // value (from a hostile provider response) would otherwise reach the DOM as
  // live markup via dangerouslySetInnerHTML. Mirrors apiPlayground/highlight.ts.
  const json = JSON.stringify(data, null, 2)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;");
  const highlighted = json
    .replace(
      /("(?:\\.|[^"\\])*")\s*:/g,
      '<span style="color:#c084fc">$1</span>:',
    )
    .replace(
      /:\s*("(?:\\.|[^"\\])*")/g,
      ': <span style="color:#34d399">$1</span>',
    )
    .replace(/:\s*(\d+\.?\d*)/g, ': <span style="color:#fbbf24">$1</span>')
    .replace(
      /:\s*(true|false|null)/g,
      ': <span style="color:#f87171">$1</span>',
    );
  return <code dangerouslySetInnerHTML={{ __html: highlighted }} />;
}

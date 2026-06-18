/** cURL command panel for the API Playground. */
import { useState, type ReactNode } from "react";

export type CurlFormat = "raw" | "jq" | "python";

interface Props {
  method: "GET" | "POST";
  effectivePath: string;
  curlHighlighted: ReactNode;
  curlCommand: string;
  curlFormat: CurlFormat;
  setCurlFormat: (f: CurlFormat) => void;
}

export function CurlPanel({
  method,
  effectivePath,
  curlHighlighted,
  curlCommand,
  curlFormat,
  setCurlFormat,
}: Props) {
  const [copied, setCopied] = useState(false);
  return (
    <div className="border border-stone-700/50">
      <div className="flex items-center justify-between px-3 py-2 bg-stone-800/50 border-b border-stone-700/50">
        <div className="flex items-center gap-2">
          <span
            className={`text-xs font-bold px-2 py-1 ${
              method === "GET"
                ? "text-blue-400 bg-blue-500/10"
                : "text-pink-400 bg-pink-500/10"
            }`}
          >
            {method}
          </span>
          <code className="text-stone-400 text-xs font-mono">
            {effectivePath}
          </code>
        </div>
        <button
          onClick={() => {
            navigator.clipboard.writeText(curlCommand);
            setCopied(true);
            setTimeout(() => setCopied(false), 1500);
          }}
          className={`px-3 py-1 text-xs font-bold transition-colors ${
            copied
              ? "text-green-400 bg-green-500/10"
              : "text-stone-400 hover:text-green-400 hover:bg-green-500/10"
          }`}
        >
          {copied ? "COPIED" : "COPY"}
        </button>
      </div>
      <pre className="px-4 py-4 text-sm font-mono overflow-auto whitespace-pre-wrap leading-relaxed">
        <code>{curlHighlighted}</code>
      </pre>
      <div className="px-4 py-3 border-t border-stone-700/50 flex items-center gap-3">
        <span className="text-[10px] text-stone-400 uppercase tracking-wider">
          Output
        </span>
        <div className="inline-flex bg-stone-800/80 border border-stone-700/50 rounded p-0.5">
          {(["raw", "jq", "python"] as const).map((fmt) => (
            <button
              key={fmt}
              onClick={() => setCurlFormat(fmt)}
              className={`px-2.5 py-0.5 text-[10px] font-bold uppercase tracking-wider rounded transition-all ${
                curlFormat === fmt
                  ? "bg-amber-500/15 text-amber-400"
                  : "text-stone-400 hover:text-stone-300"
              }`}
            >
              {fmt === "python" ? "Python" : fmt}
            </button>
          ))}
        </div>
        {curlFormat === "jq" && (
          <span className="text-[10px] text-stone-400">
            <code className="text-stone-300">brew install jq</code> for colored +
            formatted JSON
          </span>
        )}
        {curlFormat === "python" && (
          <span className="text-[10px] text-stone-400">
            Uses built-in{" "}
            <code className="text-stone-300">python3 -m json.tool</code> (no
            install needed)
          </span>
        )}
        {curlFormat === "raw" && (
          <span className="text-[10px] text-stone-400">
            Raw JSON output, no formatting
          </span>
        )}
      </div>
    </div>
  );
}

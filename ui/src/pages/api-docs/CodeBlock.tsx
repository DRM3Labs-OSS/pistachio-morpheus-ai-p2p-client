import { useState } from "react";

/** Lightweight syntax highlighter — no dependencies */
export function highlight(code: string, lang: string): React.ReactNode[] {
  const s = (cls: string, text: string, key: number) => (
    <span key={key} className={cls}>
      {text}
    </span>
  );

  const lines = code.split("\n");
  const result: React.ReactNode[] = [];
  let k = 0;

  for (let i = 0; i < lines.length; i++) {
    if (i > 0) result.push("\n");
    let line = lines[i];

    if (lang === "json") {
      // JSON: keys, strings, numbers, booleans
      const jsonRe =
        /("(?:[^"\\]|\\.)*")\s*(:)?|(\b\d+\b)|(\btrue\b|\bfalse\b|\bnull\b)|([^"0-9a-z]*)/gi;
      let m: RegExpExecArray | null;
      let last = 0;
      while ((m = jsonRe.exec(line)) !== null) {
        if (m.index > last)
          result.push(s("text-stone-300", line.slice(last, m.index), k++));
        if (m[1] && m[2])
          result.push(
            s("text-purple-400", m[1], k++),
            s("text-stone-500", m[2], k++),
          );
        else if (m[1]) result.push(s("text-green-400", m[1], k++));
        else if (m[3]) result.push(s("text-amber-400", m[3], k++));
        else if (m[4]) result.push(s("text-blue-400", m[4], k++));
        else if (m[5]) result.push(s("text-stone-300", m[5], k++));
        last = m.index + m[0].length;
        if (m[0].length === 0) {
          jsonRe.lastIndex++;
        }
      }
      if (last < line.length)
        result.push(s("text-stone-300", line.slice(last), k++));
      continue;
    }

    if (lang === "bash") {
      // Comments
      if (line.trimStart().startsWith("#")) {
        result.push(s("text-stone-500 italic", line, k++));
        continue;
      }
      // Leading command
      const cmdMatch = line.match(
        /^(\s*)(curl|export|claude|pistachio|brew|npm|pip)(\s)/,
      );
      if (cmdMatch) {
        result.push(s("text-stone-300", cmdMatch[1], k++));
        result.push(s("text-green-400 font-semibold", cmdMatch[2], k++));
        line = line.slice(cmdMatch[0].length - cmdMatch[3].length);
      }
      // Flags and strings
      const bashRe =
        /(-[A-Za-z-]+)|("(?:[^"\\]|\\.)*")|('(?:[^'\\]|\\.)*')|(\\$)|(https?:\/\/[^\s\\'"]+)|([^\s"'\\-]+|\s+)/g;
      let bm: RegExpExecArray | null;
      while ((bm = bashRe.exec(line)) !== null) {
        if (bm[1]) result.push(s("text-cyan-400", bm[1], k++));
        else if (bm[2] || bm[3])
          result.push(s("text-amber-300", bm[2] || bm[3], k++));
        else if (bm[4]) result.push(s("text-stone-600", bm[4], k++));
        else if (bm[5]) result.push(s("text-blue-400 underline", bm[5], k++));
        else result.push(s("text-stone-300", bm[6], k++));
      }
      continue;
    }

    // Python / TypeScript
    // Comments
    if (line.trimStart().startsWith("#") || line.trimStart().startsWith("//")) {
      result.push(s("text-stone-500 italic", line, k++));
      continue;
    }

    const tokenRe =
      /(from|import|const|let|var|await|async|new|export)\b|(\bdef\b|\bclass\b|\breturn\b|\bif\b|\belse\b)|(\"(?:[^\"\\]|\\.)*\"|'(?:[^'\\]|\\.)*'|`(?:[^`\\]|\\.)*`)|(\/\/.*$|#.*$)|(\b\d+\.?\d*\b)|(\b(?:True|False|None|true|false|null|undefined)\b)|(\w+)(\s*\()|([=:,.\[\]{}();])|(\s+)/g;
    let tm: RegExpExecArray | null;
    while ((tm = tokenRe.exec(line)) !== null) {
      if (tm[1]) result.push(s("text-purple-400 font-semibold", tm[1], k++));
      else if (tm[2]) result.push(s("text-purple-400", tm[2], k++));
      else if (tm[3]) result.push(s("text-amber-300", tm[3], k++));
      else if (tm[4]) result.push(s("text-stone-500 italic", tm[4], k++));
      else if (tm[5]) result.push(s("text-amber-400", tm[5], k++));
      else if (tm[6]) result.push(s("text-blue-400", tm[6], k++));
      else if (tm[7] && tm[8]) {
        result.push(s("text-green-400", tm[7], k++));
        result.push(s("text-stone-400", tm[8], k++));
      } else if (tm[9]) result.push(s("text-stone-500", tm[9], k++));
      else if (tm[10]) result.push(s("", tm[10], k++));
      else result.push(s("text-stone-300", tm[0], k++));
    }
  }
  return result;
}

export function CodeBlock({ code, lang }: { code: string; lang: string }) {
  const [copied, setCopied] = useState(false);
  return (
    <div className="relative group">
      <pre className="bg-stone-950 border border-stone-700/50 rounded-lg p-4 overflow-x-auto text-sm font-mono leading-relaxed">
        <code>{highlight(code, lang)}</code>
      </pre>
      <button
        onClick={() => {
          navigator.clipboard.writeText(code);
          setCopied(true);
          setTimeout(() => setCopied(false), 2000);
        }}
        className="absolute top-2 right-2 px-2 py-1 text-[10px] font-medium rounded bg-stone-800 border border-stone-600 text-stone-400 hover:text-white hover:border-stone-500 transition-colors opacity-0 group-hover:opacity-100"
      >
        {copied ? "Copied" : "Copy"}
      </button>
    </div>
  );
}

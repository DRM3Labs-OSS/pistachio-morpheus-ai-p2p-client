/** Single-pass syntax highlighter for live Pistachio log lines. */

import type { ReactNode } from "react";

export type LogTokenKind =
  | "plain"
  | "hex"
  | "url"
  | "amount"
  | "duration"
  | "statusOk"
  | "statusWarn"
  | "statusErr"
  | "keyValue"
  | "errorWord"
  | "okWord";

export interface LogToken {
  kind: LogTokenKind;
  text: string;
  offset: number;
}

const TOKEN_RE =
  /(https?:\/\/[^\s"'<>)]+|[a-z0-9-]+(?:\.[a-z0-9-]+)+:\d{2,5})|(0x[0-9a-fA-F]{6,})|(\b\d+(?:\.\d+)?\s*(?:MOR|ETH)\b)|(\bHTTP\s+[2345]\d\d\b)|(\b\d+(?:\.\d+)?(?:ms|s|m|h)\b)|(\b[a-zA-Z_][a-zA-Z0-9_-]*=(?:"[^"]*"|'[^']*'|[^\s,;)]+))|(\b(?:ERROR|FAILED|failed|reverted|timeout|timed out|rate[- ]limit(?:ed)?|429|403)\b)|(\b(?:OK|confirmed|reclaimed|opened|ready|healthy|succeeded)\b)/g;

const KIND_CLASSES: Record<LogTokenKind, string> = {
  plain: "",
  hex: "text-violet-400",
  url: "text-sky-400",
  amount: "text-emerald-400 font-semibold",
  duration: "text-cyan-400",
  statusOk: "text-green-400 font-semibold",
  statusWarn: "text-amber-300 font-semibold",
  statusErr: "text-red-400 font-semibold",
  keyValue: "text-amber-200",
  errorWord: "text-red-400 font-semibold",
  okWord: "text-green-400 font-semibold",
};

/** Split a log message into typed syntax tokens in one scan. */
export function tokenizeLogMessage(text: string): LogToken[] {
  const tokens: LogToken[] = [];
  let cursor = 0;

  for (const match of text.matchAll(TOKEN_RE)) {
    const start = match.index ?? 0;
    if (start > cursor) {
      tokens.push({ kind: "plain", text: text.slice(cursor, start), offset: cursor });
    }
    const raw = match[0];
    let kind: LogTokenKind = "plain";
    if (match[1]) kind = "url";
    else if (match[2]) kind = "hex";
    else if (match[3]) kind = "amount";
    else if (match[4]) {
      const code = Number(raw.replace(/\D+/g, ""));
      kind = code >= 500 ? "statusErr" : code >= 400 ? "statusWarn" : "statusOk";
    } else if (match[5]) kind = "duration";
    else if (match[6]) kind = "keyValue";
    else if (match[7]) kind = "errorWord";
    else if (match[8]) kind = "okWord";

    tokens.push({ kind, text: raw, offset: start });
    cursor = start + raw.length;
  }

  if (cursor < text.length) {
    tokens.push({ kind: "plain", text: text.slice(cursor), offset: cursor });
  }
  return tokens;
}

/** Render a syntax-highlighted log message. */
export function HighlightedLogMessage({ text }: { text: string }): ReactNode {
  const tokens = tokenizeLogMessage(text);
  return (
    <>
      {tokens.map((tok) => {
        if (tok.kind === "plain") return tok.text;
        const key = `${tok.offset}:${tok.kind}`;
        if (tok.kind === "keyValue") {
          const eq = tok.text.indexOf("=");
          return (
            <span key={key}>
              <span className="text-stone-400">{tok.text.slice(0, eq + 1)}</span>
              <span className="text-amber-300">{tok.text.slice(eq + 1)}</span>
            </span>
          );
        }
        return (
          <span key={key} className={KIND_CLASSES[tok.kind]}>
            {tok.text}
          </span>
        );
      })}
    </>
  );
}

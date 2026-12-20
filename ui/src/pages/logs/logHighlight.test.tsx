/** Unit tests for Live Log syntax highlighting. */

import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { HighlightedLogMessage, tokenizeLogMessage } from "./logHighlight";

describe("logHighlight", () => {
  it("tokenizes hex hashes, endpoints, amounts, HTTP statuses, durations, and key=value pairs", () => {
    const line =
      "Auto-reclaimed 0x0f384206623c (3.0000 MOR) from bartly.eth64.de:56432 in 142ms HTTP 200 status=ok";
    const tokens = tokenizeLogMessage(line);

    expect(tokens.some((t) => t.kind === "okWord" && t.text === "reclaimed")).toBe(true);
    expect(tokens.some((t) => t.kind === "hex" && t.text === "0x0f384206623c")).toBe(true);
    expect(tokens.some((t) => t.kind === "amount" && t.text === "3.0000 MOR")).toBe(true);
    expect(tokens.some((t) => t.kind === "url" && t.text === "bartly.eth64.de:56432")).toBe(true);
    expect(tokens.some((t) => t.kind === "duration" && t.text === "142ms")).toBe(true);
    expect(tokens.some((t) => t.kind === "statusOk" && t.text === "HTTP 200")).toBe(true);
    expect(tokens.some((t) => t.kind === "keyValue" && t.text === "status=ok")).toBe(true);
  });

  it("highlights errors and warning HTTP codes with distinct classes", () => {
    const html = renderToStaticMarkup(
      <HighlightedLogMessage text="HTTP 429 rate-limited on https://base.drpc.org — tx reverted" />,
    );
    expect(html).toContain("text-amber-300");
    expect(html).toContain("text-sky-400");
    expect(html).toContain("text-red-400");
  });
});

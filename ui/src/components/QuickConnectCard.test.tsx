import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { QuickConnectCard } from "./QuickConnectCard";

describe("QuickConnectCard", () => {
  it("renders Claude Code, Cursor, and SDK quick connect tabs", () => {
    const html = renderToStaticMarkup(<QuickConnectCard apiKey="pst_test123" />);
    expect(html).toContain("Quick Connect");
    expect(html).toContain("Claude Code");
    expect(html).toContain("Cursor");
    expect(html).toContain("OpenAI SDK");
    expect(html).toContain("Anthropic SDK");
    expect(html).toContain("ANTHROPIC_BASE_URL");
    expect(html).toContain("pst_test123");
    expect(html).toContain("Test Connection");
  });
});

/**
 * The raw Response tab shows a provider's bytes. A provider controls those
 * bytes, so markup inside a completion must render as text, never as live
 * HTML on the dashboard origin (which also serves the wallet and admin API).
 */
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { extractMediaUrls } from "../../api/client/inference/chat";
import { ChatMessageBubble } from "./ChatMessageBubble";
import { SyntaxHighlightedJson } from "./ChatMessageParts";

const hostile = "<img src=x onerror=alert(document.domain)>";

function render(data: unknown): string {
  return renderToStaticMarkup(<SyntaxHighlightedJson data={data} />);
}

describe("SyntaxHighlightedJson", () => {
  it("renders a completion holding <img onerror> as text", () => {
    const html = render({
      choices: [{ message: { role: "assistant", content: hostile } }],
    });
    expect(html).not.toContain("<img");
    expect(html).toContain("&lt;img src=x onerror=alert(document.domain)&gt;");
  });

  it("escapes markup in a key as well as a value", () => {
    const html = render({ [hostile]: "</code><script>alert(1)</script>" });
    expect(html).not.toMatch(/<(img|script)\b/);
    expect(html).not.toContain("</code><");
  });

  it("escapes & so an entity in the response is shown, not decoded", () => {
    const html = render({ content: "&lt;b&gt;" });
    expect(html).toContain("&amp;lt;b&amp;gt;");
  });

  it("keeps the highlighting spans", () => {
    const html = render({ model: "llama", n: 1, ok: true });
    expect(html).toContain('<span style="color:#c084fc">"model"</span>');
    expect(html).toContain('<span style="color:#34d399">"llama"</span>');
  });
});

describe("Multimodal image & video rendering", () => {
  it("extracts safe image/video URLs and blocks javascript: schemes", () => {
    const urls = extractMediaUrls([
      {
        type: "image_url",
        image_url: { url: "data:image/png;base64,iVBORw0KGgo=" },
      },
      {
        type: "video_url",
        video_url: { url: "https://example.com/clip.mp4" },
      },
      {
        type: "image_url",
        image_url: { url: "javascript:alert(1)" },
      },
    ]);
    expect(urls).toEqual([
      "data:image/png;base64,iVBORw0KGgo=",
      "https://example.com/clip.mp4",
    ]);
  });

  it("renders inline images and videos in ChatMessageBubble", () => {
    const html = renderToStaticMarkup(
      <ChatMessageBubble
        msg={{
          id: "m1",
          role: "assistant",
          content: "Generated output:",
          images: ["data:image/png;base64,iVBORw0KGgo="],
          videos: ["data:video/mp4;base64,AAAAIGZ0eXA="],
        }}
      />,
    );
    expect(html).toContain("<img");
    expect(html).toContain("data:image/png;base64,iVBORw0KGgo=");
    expect(html).toContain("<video");
    expect(html).toContain("data:video/mp4;base64,AAAAIGZ0eXA=");
    expect(html).toContain("Download");
  });
});

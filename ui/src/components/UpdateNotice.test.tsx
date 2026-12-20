import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { entryAsset, UpdateNotice } from "./UpdateNotice";

it("identifies the local entry bundle and ignores chunks and external pages", () => {
  expect(entryAsset('<script type="module" crossorigin src="/assets/index-a_B-1.js"></script>'))
    .toBe("/assets/index-a_B-1.js");
  expect(entryAsset('<script src="/assets/chunk-X.js"></script>')).toBeUndefined();
  expect(entryAsset('<script src="https://example.org/assets/index-X.js"></script>')).toBeUndefined();
  expect(entryAsset("Gateway unavailable")).toBeUndefined();
});

it("offers a manual reload and a way to defer while chatting", () => {
  const html = renderToStaticMarkup(<UpdateNotice onDismiss={() => {}} />);
  expect(html).toContain('role="status"');
  expect(html).toContain("Reload");
  expect(html).toContain("Later");
  expect(html).toContain("save any drafts");
});

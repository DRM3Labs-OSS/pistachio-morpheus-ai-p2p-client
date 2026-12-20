import { test, expect } from "@playwright/test";

for (const mode of ["setup", "setup_rpc"]) {
  for (const [width, height] of [[320, 420], [800, 360]]) {
    test(`${mode} scrolls at ${width}x${height}`, async ({ page }) => {
      await page.setViewportSize({ width, height });
      await page.route("**/inference/api/sdk/status", route =>
        route.fulfill({ json: { mode, hasWallet: mode === "setup_rpc" } }),
      );
      await page.goto("/");
      const view = page.getByRole("main", { name: "Pistachio setup" });
      await expect(view.getByRole("heading").first()).toBeInViewport();
      expect(await view.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
      await page.mouse.move(width / 2, height / 2);
      await page.mouse.wheel(0, 3000);
      await expect(view.locator("footer")).toBeInViewport({ ratio: 0.99 });
      await page.mouse.wheel(0, -3000);
      await expect(view.locator("img")).toBeInViewport();
    });
  }
}

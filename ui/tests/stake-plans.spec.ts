import { test, expect } from '@playwright/test';

// These assertions are intentionally minimal and stable. The previous version
// hardcoded a default plan name ("Starter 5x10") and specific model names
// (Kimi K2.5, GLM 5, etc.) that have all been replaced as the auto-staker
// design evolved. New shape after 42f824a:
//   - Sidebar nav link reads "Auto-Staker", not "Stake Plans"
//   - Default state on a fresh install is "None selected, auto-staking off"
//     (no hardcoded default plan)
//   - The selected-plan banner is the source of truth for what the
//     auto-staker is doing
//
// Anything more specific than these belongs in a fixture-based test that
// stubs /admin/api/plan + /admin/api/templates so it doesn't depend on
// whatever the user happens to have configured.

test.describe('Auto-Staker page', () => {
  test.beforeEach(async ({ page }) => {
    await page.goto('/stake-plans');
    await page.evaluate(() => localStorage.clear());
    await page.reload();
    await page.waitForLoadState('networkidle');
  });

  test('page loads without crashing', async ({ page }) => {
    await page.goto('/stake-plans');
    await page.waitForLoadState('networkidle');
    // The page must render its main heading or the selected-plan banner.
    // One or the other is enough — both being absent indicates a crash.
    const banner = page.locator('text=/Selected Plan|None selected, auto-staking off/i');
    await expect(banner).toBeVisible({ timeout: 10_000 });
  });

  test('selected-plan banner reflects current state', async ({ page }) => {
    await page.goto('/stake-plans');
    await page.waitForLoadState('networkidle');

    // Either we see the active-plan branch (green text + plan name) or the
    // idle branch ("None selected, auto-staking off"). Both are valid; we
    // just assert one of them is present so the banner is functional.
    const activeOrIdle = page.locator('text=/Selected Plan|None selected, auto-staking off/i');
    await expect(activeOrIdle).toBeVisible({ timeout: 10_000 });
  });

  test('Switch Plan card is present', async ({ page }) => {
    await page.goto('/stake-plans');
    await page.waitForLoadState('networkidle');

    await expect(page.locator('text=Switch Plan')).toBeVisible({ timeout: 10_000 });
  });

  test('sidebar nav links to /stake-plans', async ({ page }) => {
    await page.goto('/');
    await page.waitForLoadState('networkidle');

    const navLink = page.locator('a[href*="/stake-plans"]').first();
    await expect(navLink).toBeVisible({ timeout: 10_000 });
    // Label reads "Auto-Staker" as of 2026-04 nav rename.
    await expect(navLink).toContainText(/Auto-Staker|Stake Plans/i);
  });
});

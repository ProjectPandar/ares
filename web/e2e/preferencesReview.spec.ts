import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

async function ready(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
}

test("Control+P opens Preferences; other dialogs and modified chords do not", async ({ page }) => {
  await ready(page);
  const preferences = page.getByRole("dialog", { name: "Preferences", exact: true });
  await page.keyboard.press("Control+p");
  await expect(preferences).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(preferences).toHaveCount(0);

  await page.keyboard.press("Control+Shift+p");
  await expect(preferences).toHaveCount(0);
  await page.keyboard.press("Control+Alt+p");
  await expect(preferences).toHaveCount(0);

  await page.keyboard.press("?");
  const shortcuts = page.getByRole("dialog", { name: "Keyboard Shortcuts", exact: true });
  await expect(shortcuts).toBeVisible();
  await page.keyboard.press("Control+p");
  await expect(preferences).toHaveCount(0);
  await expect(shortcuts).toBeVisible();
});

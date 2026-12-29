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

test("the top menu holds Preferences directly", async ({ page }) => {
  await ready(page);
  await page.getByRole("button", { name: "Menu", exact: true }).click();
  const menu = page.getByRole("menu", { name: "Menu", exact: true });
  await expect(menu).toBeVisible();
  await expect(menu.getByRole("menuitem")).toHaveText([/Preferences/]);
  await expect(page.getByRole("button", { name: "View", exact: true })).toHaveCount(0);
  await menu.getByRole("menuitem", { name: "Preferences", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Preferences", exact: true });
  await expect(dialog).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
});

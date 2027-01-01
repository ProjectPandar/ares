import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { openApp } from "./platerOpsOracle";

test("a phone tap opens a menu submenu and its rows fit", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await page.getByRole("button", { name: "File", exact: true }).tap();
  const menu = page.getByRole("menu", { name: "File", exact: true });
  await menu.getByRole("menuitem", { name: "Export", exact: true }).tap();
  const submenu = page.getByRole("menu", { name: "Export", exact: true });
  await expect(submenu).toBeVisible();
  const box = await submenu.boundingBox();
  expect(box!.width).toBeLessThanOrEqual(390);
  const row = await submenu.getByRole("menuitem").first().boundingBox();
  expect(row!.height).toBeGreaterThanOrEqual(44);
});

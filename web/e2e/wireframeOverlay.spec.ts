import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp } from "./platerOpsOracle";
import { shownTab } from "./shownTab";

const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-prism.3mf", import.meta.url));
const wireframe = async (page: Page) => {
  const raw = await shownTab(page).getByTestId("viewport").getAttribute("data-wireframe");
  return raw ? (JSON.parse(raw) as { show: boolean; meshes: number; colorPainting: boolean }) : null;
};

test("Ctrl+Shift+Enter toggles the volume wireframe in Prepare only and resets on reload", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  await importAppFixture(page, "cut-prism.3mf", new Uint8Array(readFileSync(fixture)));
  await expect.poll(async () => (await wireframe(page))?.meshes ?? -1).toBe(0);
  await page.keyboard.press("Control+Shift+Enter");
  await expect.poll(async () => (await wireframe(page))?.meshes ?? 0).toBeGreaterThan(0);
  expect((await wireframe(page))?.show).toBe(true);
  await page.keyboard.press("Control+Shift+Enter");
  await expect.poll(async () => (await wireframe(page))?.meshes ?? -1).toBe(0);
  expect((await wireframe(page))?.show).toBe(false);
  await page.keyboard.press("Control+Shift+Enter");
  await expect.poll(async () => (await wireframe(page))?.meshes ?? 0).toBeGreaterThan(0);
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect.poll(async () => (await wireframe(page))?.meshes ?? -1).toBe(0);
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await expect.poll(async () => (await wireframe(page))?.meshes ?? -1).toBe(0);
  expect((await wireframe(page))?.show).toBe(false);
});

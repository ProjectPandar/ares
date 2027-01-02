import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import { fixture, fitObjects, poll, viewport } from "./measureFixture";
import { project } from "./cameraProjection";
import { setView } from "./groupTransformPointer";
import { pixel } from "./pixels";

async function fitPlate(page: Page) {
  await page.getByRole("button", { name: "Fit camera to scene or selected object." }).click();
  await poll(async () => viewport(page).getAttribute("data-drawing")).toBe(null);
}

test("rebuilding the bed from below keeps the plate surface hidden", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  await importAppFixture(page, "section-pixels.3mf", new Uint8Array(fixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await fitObjects(page);
  await fitPlate(page);
  await setView(page, "Bottom");
  const at = await project(page, [155, 105, 0]);
  const [px, py] = await project(page, [155, 105, 0]);
  const before = await pixel(page, [px, py]);
  const toolbar = page.getByRole("toolbar", { name: "Canvas toolbar" });
  await toolbar.getByRole("button", { name: "View menu" }).click();
  const menu = page.getByRole("menu", { name: "View menu" });
  await menu.getByRole("menuitemcheckbox", { name: "Axes" }).click();
  await expect(menu.getByRole("menuitemcheckbox", { name: "Axes" })).toHaveAttribute("aria-checked", "false");
  await poll(async () => viewport(page).getAttribute("data-drawing")).toBe(null);
  const after = await pixel(page, [px, py]);
  expect(after, `before ${before} after ${after} at ${at} point ${px},${py}`).toBe(before);
});

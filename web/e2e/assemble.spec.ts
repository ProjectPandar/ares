// Assembly tool (ONLY_ASSEMBLY): face/point modes, wrong-feature warnings, face-face
// actions with auto-drop and W24 undo/redo, saved project transform.
import { readFileSync } from "node:fs";
import { expect } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import {
  fixture,
  poll,
  viewport,
  panel as measurePanel,
  selection as measureSelection,
  position,
  clickWorld,
  selectBoth,
  fitObjects,
  D_TOP,
  CUBE_TOP,
} from "./measureFixture";

const panel = (page: Parameters<typeof measurePanel>[0]) => page.getByRole("region", { name: "Assemble", exact: true });
const selection = (page: Parameters<typeof measureSelection>[0], index: 0 | 1) =>
  panel(page).locator(".measure-selection").nth(index).locator(".measure-selection-value");

async function saveProject(page: Parameters<typeof panel>[0], path: string) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("menuitem", { name: "Save Project", exact: true }).click(),
  ]);
  await download.saveAs(path);
}

function savedCubeTransform(path: string): number[] {
  const entries = unzipSync(readFileSync(path));
  for (const [name, bytes] of Object.entries(entries)) {
    if (!name.startsWith("3D/") || !name.endsWith(".model")) continue;
    const model = strFromU8(bytes);
    const match = model.match(/<item\b[^>]*objectid="3"[^>]*>/u);
    if (!match) continue;
    const transform = match[0].match(/transform="([^"]+)"/u);
    if (!transform) continue;
    return transform[1].trim().split(/\s+/u).map(Number);
  }
  throw new Error(`object 3 transform not found in ${path}`);
}

test("Assemble opens with Y, picks two faces, applies a face action, saves, undoes and redoes", async ({
  page,
}, testInfo) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "assemble.3mf", new Uint8Array(fixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await expect(viewport(page).locator("canvas")).toBeVisible();
  await selectBoth(page);
  await fitObjects(page);

  await page.keyboard.press("y");
  await expect(panel(page)).toBeVisible();
  await expect(viewport(page)).toHaveCount(1);
  const toolbar = page.getByRole("toolbar", { name: "Gizmos" });
  await expect(toolbar.getByRole("button", { name: "Assemble", exact: true })).toHaveAttribute("aria-pressed", "true");

  await clickWorld(page, D_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Plane");
  await clickWorld(page, CUBE_TOP);
  await poll(() => selection(page, 1).textContent()).toBe("Plane");
  await expect(panel(page).getByRole("alert")).toContainText("It is recommended to assemble objects first");

  const center = panel(page).getByRole("button", { name: "Center coincidence", exact: true });
  await expect(center).toBeEnabled();
  await center.click();
  await expect.poll(async () => Number(await position(page, "X").inputValue())).toBeGreaterThan(111);
  await expect(position(page, "X")).toHaveValue("112.95");
  await expect(position(page, "Y")).toHaveValue("110.00");
  await expect(position(page, "Z")).toHaveValue("5.00");

  const saved = testInfo.outputPath("assembled.3mf");
  await saveProject(page, saved);
  const moved = savedCubeTransform(saved);
  expect(moved[9]).toBeCloseTo(112.9467, 3);
  expect(moved[10]).toBeCloseTo(110, 5);
  expect(moved[11]).toBeCloseTo(5, 5);

  await page.keyboard.press("ControlOrMeta+z");
  await expect(position(page, "X")).toHaveValue("140.00");
  await expect(position(page, "Y")).toHaveValue("110.00");
  await expect(position(page, "Z")).toHaveValue("5.00");
  const undone = testInfo.outputPath("undone.3mf");
  await saveProject(page, undone);
  const restored = savedCubeTransform(undone);
  expect(restored[9]).toBeCloseTo(140, 5);
  expect(restored[10]).toBeCloseTo(110, 5);
  expect(restored[11]).toBeCloseTo(5, 5);

  await page.keyboard.press("ControlOrMeta+y");
  await expect(position(page, "X")).toHaveValue("112.95");
  await panel(page).getByRole("button", { name: "Done", exact: true }).click();
  await expect(panel(page)).toHaveCount(0);
});

test("Assemble opens from the toolbar and warns about the wrong feature kind", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "assemble-warning.3mf", new Uint8Array(fixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await selectBoth(page);
  await fitObjects(page);

  const toolbar = page.getByRole("toolbar", { name: "Gizmos" });
  await toolbar.getByRole("button", { name: "Assemble", exact: true }).click();
  await expect(panel(page)).toBeVisible();
  await panel(page).getByRole("combobox", { name: "Mode", exact: true }).selectOption("point");
  await expect.poll(() => panel(page).locator(".measure-hint").textContent()).toContain("Select 2 points or circles");
  await clickWorld(page, D_TOP);
  await expect(panel(page).getByRole("alert")).toContainText("Warning: please select Point's or Circle's feature.");
  await expect(panel(page).locator(".measure-selection").nth(0).locator(".measure-selection-value")).toHaveText("None");
  await panel(page).getByRole("button", { name: "Done", exact: true }).click();
  await expect(panel(page)).toHaveCount(0);
});

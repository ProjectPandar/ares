// Assembly tool (ONLY_ASSEMBLY): face/point modes, wrong-feature warnings, face-face
// actions with auto-drop and W24 undo/redo, saved project transform.
import { readFileSync } from "node:fs";
import { expect } from "@playwright/test";
import { downloadProjectFile } from "./projectDownload";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import {
  fixture,
  poll,
  viewport,
  panel as measurePanel,
  selection as measureSelection,
  clickWorld,
  screenPoint,
  selectBoth,
  fitObjects,
  D_TOP,
  CUBE_TOP,
} from "./measureFixture";

const panel = (page: Parameters<typeof measurePanel>[0]) => page.getByRole("region", { name: "Assemble", exact: true });
const selection = (page: Parameters<typeof measureSelection>[0], index: 0 | 1) =>
  panel(page).locator(".measure-selection-value").nth(index);

const rounded = (value: number) => Number(value.toFixed(2));

/** The moved cube's world matrix (the copy with the largest X; Group operations owns the panel). */
async function cubeTranslation(page: Parameters<typeof uiProbe>[0]) {
  const matrices = (await uiProbe(page)).objects.flatMap((object) =>
    object.instances.map((instance) => instance.matrix),
  );
  return matrices.reduce((best, matrix) => (matrix[12] > best[12] ? matrix : best));
}

async function saveProject(page: Parameters<typeof panel>[0], path: string) {
  await downloadProjectFile(page, path);
}

/** The moved cube's world position; with two objects selected the sidebar shows the group fields. */
const cubeAt = async (page: Parameters<typeof panel>[0]) =>
  (await uiProbe(page)).objects[1].instances[0].matrix.slice(12, 15).map((value) => value.toFixed(2));

function savedCubeTransform(path: string): number[] {
  const model = strFromU8(unzipSync(readFileSync(path))["3D/3dmodel.model"]);
  const resource = model.split("<object").find((part) => part.includes("cube10.stl_2"));
  const id = resource?.match(/^\s+id="(\d+)"/u)?.[1];
  if (!id) throw new Error(`cube object not found in ${path}`);
  const item = model.match(new RegExp(`<item\\b[^>]*objectid="${id}"[^>]*>`, "u"));
  const transform = item?.[0].match(/transform="([^"]+)"/u);
  if (!transform) throw new Error(`cube item transform not found in ${path}`);
  return transform[1].trim().split(/\s+/u).map(Number);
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
  await poll(() => cubeAt(page)).toEqual(["112.92", "110.00", "5.00"]);
  await expect.poll(async () => (await cubeTranslation(page))[12]).toBeGreaterThan(111);
  expect(rounded((await cubeTranslation(page))[12])).toBe(112.92);
  expect(rounded((await cubeTranslation(page))[13])).toBe(110);
  expect(rounded((await cubeTranslation(page))[14])).toBe(5);

  const saved = testInfo.outputPath("assembled.3mf");
  await saveProject(page, saved);
  const moved = savedCubeTransform(saved);
  expect(moved[9]).toBeCloseTo(112.921444, 5);
  expect(moved[10]).toBeCloseTo(110, 5);
  expect(moved[11]).toBeCloseTo(5, 5);

  await page.keyboard.press("ControlOrMeta+z");
  await poll(() => cubeAt(page)).toEqual(["140.00", "110.00", "5.00"]);
  expect(rounded((await cubeTranslation(page))[12])).toBe(140);
  expect(rounded((await cubeTranslation(page))[13])).toBe(110);
  expect(rounded((await cubeTranslation(page))[14])).toBe(5);
  const undone = testInfo.outputPath("undone.3mf");
  await saveProject(page, undone);
  const restored = savedCubeTransform(undone);
  expect(restored[9]).toBeCloseTo(140, 5);
  expect(restored[10]).toBeCloseTo(110, 5);
  expect(restored[11]).toBeCloseTo(5, 5);

  await page.keyboard.press("ControlOrMeta+y");
  await poll(() => cubeAt(page)).toEqual(["112.92", "110.00", "5.00"]);
  expect(rounded((await cubeTranslation(page))[12])).toBe(112.92);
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
  await expect(panel(page).locator(".measure-selection-value").nth(0)).toHaveText("None");
  await panel(page).getByRole("button", { name: "Done", exact: true }).click();
  await expect(panel(page)).toHaveCount(0);
});

async function shiftPoint(page: Parameters<typeof clickWorld>[0], point: [number, number, number]) {
  const [x, y] = await screenPoint(page, point);
  await page.keyboard.down("Shift");
  await page.mouse.move(x, y);
  await poll(async () => (await panel(page).getAttribute("data-measure-point")) ?? "").not.toBe("");
  await page.mouse.down();
  await page.mouse.up();
  await page.keyboard.up("Shift");
}

test("Assemble fields ignore an unchanged blur and X/Y/Z refresh after move and undo", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "assemble-fields.3mf", new Uint8Array(fixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await selectBoth(page);
  await fitObjects(page);
  await page.keyboard.press("y");
  await expect(panel(page)).toBeVisible();

  await clickWorld(page, D_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Plane");
  await clickWorld(page, CUBE_TOP);
  await poll(() => selection(page, 1).textContent()).toBe("Plane");
  const parallel = panel(page).getByRole("spinbutton", { name: "Parallel distance", exact: true });
  await expect(parallel).toHaveValue("8.00");
  await parallel.focus();
  await page.keyboard.press("Tab");
  await poll(() => cubeAt(page)).toEqual(["140.00", "110.00", "5.00"]);
  expect(rounded((await cubeTranslation(page))[12])).toBe(140);
  expect(rounded((await cubeTranslation(page))[13])).toBe(110);
  expect(rounded((await cubeTranslation(page))[14])).toBe(5);

  await panel(page).getByRole("combobox", { name: "Mode", exact: true }).selectOption("point");
  await shiftPoint(page, D_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Point on plane");
  await shiftPoint(page, CUBE_TOP);
  await poll(() => selection(page, 1).textContent()).toBe("Point on plane");
  const x = panel(page).getByRole("spinbutton", { name: "Distance X", exact: true });
  await expect(x).toHaveValue("28.00");
  await expect(panel(page).getByRole("spinbutton", { name: "Distance Z", exact: true })).toBeDisabled();
  await x.focus();
  await page.keyboard.press("Tab");
  await poll(() => cubeAt(page)).toEqual(["140.00", "110.00", "5.00"]);
  expect(rounded((await cubeTranslation(page))[12])).toBe(140);
  await x.fill("30");
  await x.press("Enter");
  await poll(() => cubeAt(page)).toEqual(["142.00", "110.00", "5.00"]);
  await expect.poll(async () => rounded((await cubeTranslation(page))[12])).toBe(142);
  await expect(x).toHaveValue("30.00");
  await page.keyboard.press("ControlOrMeta+z");
  await poll(() => cubeAt(page)).toEqual(["140.00", "110.00", "5.00"]);
  await expect.poll(async () => rounded((await cubeTranslation(page))[12])).toBe(140);
  await poll(() => selection(page, 0).textContent()).toBe("None");
  await shiftPoint(page, D_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Point on plane");
  await shiftPoint(page, CUBE_TOP);
  await poll(() => selection(page, 1).textContent()).toBe("Point on plane");
  await expect(panel(page).getByRole("spinbutton", { name: "Distance X", exact: true })).toHaveValue("28.00");
});

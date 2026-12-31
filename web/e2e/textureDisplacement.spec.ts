// Texture displacement Standard panel, first vertical slice: the three window-baked projects,
// a fresh cube's picture/depth/paint/bake/undo chain, and Stop during a bake.
import { expect, type Page } from "@playwright/test";
import { fresh } from "./colourPaintingProject";
import { test } from "./failureDiagnostics";
import {
  WINDOW_CASES,
  bakeAndWait,
  expectWindowBakedEqual,
  geometry,
  hasTextureJson,
  modelFilesEqual,
  openReady,
  openTextureTool,
  repositoryRoot,
  saveProjectAs,
  selectObject,
  texturePanel,
  viewport,
} from "./textureDisplacementProject";

async function deleteAllObjects(page: Page) {
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  const remove = page.getByRole("menuitem", { name: "Delete All", exact: true });
  await expect(remove).toBeEnabled();
  await remove.click();
  await expect(page.getByTestId("object-count")).toHaveText("0");
}

async function addCube(page: Page) {
  const canvas = (await viewport(page).locator("canvas").boundingBox())!;
  await page.mouse.click(canvas.x + canvas.width * 0.25, canvas.y + canvas.height * 0.25, { button: "right" });
  const menu = page.getByRole("menu", { name: "Default menu", exact: true });
  await expect(menu).toBeVisible();
  await menu.getByRole("menuitem", { name: "Add Primitive", exact: true }).click();
  await page
    .getByRole("menu", { name: "Add Primitive", exact: true })
    .getByRole("menuitem", { name: "Cube", exact: true })
    .click();
  const dialog = page.getByRole("dialog", { name: "Cube", exact: true });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("object-list")).toContainText("Cube");
  await selectObject(page, /Cube/);
}

async function saveWhen(page: Page, path: string, ready: (path: string) => boolean) {
  await expect
    .poll(
      async () => {
        await saveProjectAs(page, path);
        try {
          return ready(path);
        } catch {
          return false;
        }
      },
      { timeout: 60_000, intervals: [300, 600, 1000] },
    )
    .toBe(true);
}

test("the three window-baked projects bake and save equal to the real window's files", async ({ page }) => {
  test.setTimeout(600_000);
  for (const entry of WINDOW_CASES) {
    await openReady(page, `${repositoryRoot}${entry.input}`);
    await openTextureTool(page, /tetra/i);
    await bakeAndWait(page, entry.note);
    const saved = `${fresh("texture-displacement", entry.name)}saved.3mf`;
    await saveProjectAs(page, saved);
    expectWindowBakedEqual(saved, `${repositoryRoot}${entry.window}`, entry.name);
  }
});

test("a new cube takes a picture, depth, brush stroke, bakes, and undoes step by step", async ({ page }) => {
  test.setTimeout(600_000);
  page.setDefaultTimeout(30_000);
  const work = fresh("texture-displacement", "cube");
  await openReady(page, `${repositoryRoot}${WINDOW_CASES[0].window}`);
  await deleteAllObjects(page);
  await addCube(page);
  const untouched = `${work}untouched.3mf`;
  await saveProjectAs(page, untouched);
  const before = geometry(untouched);
  expect(before.triangles).toBe(12);
  expect(before.painted).toBe(false);

  await openTextureTool(page, /Cube/);
  const panel = texturePanel(page);
  // Opening with an empty stack adds one layer with the first library picture as its own undo step.
  await expect(panel.getByRole("button", { name: "Bark", exact: true })).toBeVisible({ timeout: 60_000 });
  await expect(panel.getByRole("button", { name: "Bake", exact: true })).toBeDisabled();

  // Another picture: Grid, then depth 0.8.
  await panel.getByRole("button", { name: "Bark", exact: true }).click();
  const picker = panel.getByRole("dialog", { name: "Choose a texture", exact: true });
  await expect(picker).toBeVisible();
  await expect(picker.locator("img").first()).toBeVisible();
  await picker.getByRole("button", { name: "Grid", exact: true }).click();
  await expect(picker).toHaveCount(0);
  await expect(panel.getByRole("button", { name: "Grid", exact: true })).toBeVisible();
  await panel.getByRole("spinbutton", { name: "Depth", exact: true }).fill("0.8");
  await expect(panel.getByRole("spinbutton", { name: "Depth", exact: true })).toHaveValue("0.8");

  // A mouse brush stroke across the visible top face.
  await expect
    .poll(async () => JSON.parse((await viewport(page).getAttribute("data-gizmo")) ?? "{}").mode)
    .toBe("textureDisplacement");
  const { corners } = JSON.parse((await viewport(page).getAttribute("data-gizmo"))!) as { corners: [number, number][] };
  const top = corners.slice(4);
  const centre: [number, number] = [
    top.reduce((sum, point) => sum + point[0], 0) / top.length,
    top.reduce((sum, point) => sum + point[1], 0) / top.length,
  ];
  const end: [number, number] = [centre[0] * 0.7 + top[3][0] * 0.3, centre[1] * 0.7 + top[3][1] * 0.3];
  const canvas = (await viewport(page).locator("canvas").boundingBox())!;
  await page.mouse.move(canvas.x + centre[0], canvas.y + centre[1]);
  await page.mouse.down();
  await page.mouse.move(canvas.x + end[0], canvas.y + end[1], { steps: 12 });
  await page.mouse.up();
  await expect(panel.getByRole("button", { name: "Erase whole model", exact: true })).toBeEnabled({ timeout: 30_000 });
  const painted = `${work}painted.3mf`;
  await saveWhen(page, painted, (path) => geometry(path).painted);

  await panel.getByRole("button", { name: "Bake", exact: true }).click();
  await expect(panel.locator(".texture-note")).not.toContainText("Model: 12 triangles", { timeout: 300_000 });
  await expect(panel.getByRole("button", { name: "Stop", exact: true })).toHaveCount(0);
  const baked = `${work}baked.3mf`;
  await saveProjectAs(page, baked);
  const after = geometry(baked);
  expect(after.triangles).not.toBe(before.triangles);
  expect(after.zExtent).not.toBeCloseTo(before.zExtent, 3);
  expect(after.painted).toBe(false);

  const undo = async (path: string, ready: (path: string) => boolean) => {
    await panel.getByRole("heading", { name: "Texture displacement", exact: true }).click();
    await page.keyboard.press("Control+z");
    await saveWhen(page, path, ready);
  };
  const undoBake = `${work}undo-bake.3mf`;
  await undo(undoBake, (path) => {
    const current = geometry(path);
    return current.triangles === before.triangles && current.painted && hasTextureJson(path);
  });
  expect(geometry(undoBake).zExtent).toBeCloseTo(before.zExtent, 4);

  const undoPaint = `${work}undo-paint.3mf`;
  await undo(undoPaint, (path) => !geometry(path).painted && geometry(path).triangles === before.triangles);

  const undoPicture = `${work}undo-picture.3mf`;
  await undo(undoPicture, (path) => {
    const files = geometry(path).files;
    const name = Object.keys(files).find(
      (candidate) => candidate.endsWith(".json") && candidate.includes("texture_displacement"),
    );
    if (!name) return false;
    const layer = JSON.parse(new TextDecoder().decode(files[name])).layers[0];
    return layer.name === "Bark";
  });

  const undoLayer = `${work}undo-layer.3mf`;
  await undo(undoLayer, (path) => !hasTextureJson(path) && modelFilesEqual(path, untouched));
  expect(geometry(undoLayer).triangles).toBe(before.triangles);
});

test("Stop during a bake leaves mesh, paint and undo stack unchanged and the tool usable", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("texture-displacement", "stop");
  const entry = WINDOW_CASES[2];
  await openReady(page, `${repositoryRoot}${entry.input}`);
  await openTextureTool(page, /tetra/i);
  const panel = texturePanel(page);
  const bake = panel.getByRole("button", { name: "Bake", exact: true });
  await expect(bake).toBeEnabled({ timeout: 60_000 });
  const before = `${work}before.3mf`;
  await saveProjectAs(page, before);
  const untouched = geometry(before);

  await bake.click();
  const stop = panel.getByRole("button", { name: "Stop", exact: true });
  await expect(stop).toBeVisible({ timeout: 30_000 });
  await stop.click();
  await expect(stop).toHaveCount(0, { timeout: 60_000 });
  await expect(panel.getByRole("button", { name: "Bake", exact: true })).toBeVisible();
  const stopped = `${work}stopped.3mf`;
  await saveProjectAs(page, stopped);
  expect(modelFilesEqual(stopped, before)).toBe(true);
  expect(geometry(stopped).triangles).toBe(untouched.triangles);
  expect(geometry(stopped).painted).toBe(true);
  expect(hasTextureJson(stopped)).toBe(true);

  // The tool is usable again: Bake now completes the same window file.
  await bakeAndWait(page, entry.note);
  const baked = `${work}baked.3mf`;
  await saveProjectAs(page, baked);
  expectWindowBakedEqual(baked, `${repositoryRoot}${entry.window}`, entry.name);
});

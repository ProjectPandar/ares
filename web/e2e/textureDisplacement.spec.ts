// Texture displacement Standard panel, first vertical slice: the three window-baked projects,
// a fresh cube's picture/depth/paint/bake/undo chain, and Stop during a bake.
import { readFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import { fresh } from "./colourPaintingProject";
import { test } from "./failureDiagnostics";
import {
  WINDOW_CASES,
  bakeAndWait,
  archive,
  expectWindowBakedEqual,
  geometry,
  hasTextureJson,
  modelFilesEqual,
  paintTextureState,
  previewProbe,
  openReady,
  openTextureTool,
  repositoryRoot,
  saveProjectAs,
  selectObject,
  texturePanel,
  textureState,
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

test("the Standard panel has the window's Paint row, one tool row, layer heading and DragNumber fields", async ({
  page,
}) => {
  test.setTimeout(180_000);
  await openReady(page, `${repositoryRoot}${WINDOW_CASES[0].input}`);
  await openTextureTool(page, /tetra/i);
  const panel = texturePanel(page);
  await expect(panel.getByRole("button", { name: "Grid", exact: true })).toBeVisible({ timeout: 60_000 });
  const box = async (locator: ReturnType<Page["locator"]>) => {
    await expect(locator).toBeVisible();
    const value = await locator.boundingBox();
    expect(value, await locator.evaluate((element) => element.outerHTML)).not.toBeNull();
    return value!;
  };
  // Row 1: Paint, into <layer>, plus, minus on one line; the plus/minus icons keep their circles.
  const paintRow = panel.locator(".texture-row-paint");
  const paintLabel = paintRow.getByText("Paint", { exact: true });
  const into = paintRow.getByText(/^into /);
  const plus = paintRow.getByRole("button", { name: "Paint", exact: true });
  const minus = paintRow.getByRole("button", { name: "Erase", exact: true });
  const row1 = await Promise.all([paintLabel, into, plus, minus].map(box));
  for (const item of row1)
    expect(Math.abs(item.y + item.height / 2 - (row1[0].y + row1[0].height / 2))).toBeLessThan(6);
  expect(row1[0].x).toBeLessThan(row1[1].x);
  expect(row1[1].x).toBeLessThan(row1[2].x);
  expect(row1[2].x).toBeLessThan(row1[3].x);
  for (const button of [plus, minus]) {
    const natural = await button
      .locator("img")
      .last()
      .evaluate((image: HTMLImageElement) => image.naturalWidth);
    expect(natural).toBeGreaterThan(0);
  }
  // Row 2: brush, select whole, erase whole, size field, circle, sphere on one line.
  const tools = panel.locator(".texture-row-tools");
  const row2 = await Promise.all(
    [
      tools.getByRole("button", { name: "Brush", exact: true }),
      tools.getByRole("button", { name: "Select whole model", exact: true }),
      tools.getByRole("button", { name: "Erase whole model", exact: true }),
      tools.getByLabel("Brush size", { exact: true }),
      tools.getByRole("button", { name: "Circle", exact: true }),
      tools.getByRole("button", { name: "Sphere", exact: true }),
    ].map(box),
  );
  for (const item of row2)
    expect(Math.abs(item.y + item.height / 2 - (row2[0].y + row2[0].height / 2))).toBeLessThan(6);
  // Heading with count, layer row without a second depth summary.
  const layersHeading = panel.getByText("Texture layers", { exact: true });
  const count = panel.getByText("1 / 8", { exact: true });
  const head = await Promise.all([layersHeading, count].map(box));
  expect(Math.abs(head[0].y - head[1].y)).toBeLessThan(6);
  expect(head[1].x).toBeGreaterThan(head[0].x);
  const card = panel.locator(".texture-layer-card");
  await expect(card).toContainText("Grid");
  await expect(card).not.toContainText("0.400 mm");
  await expect(panel.getByRole("button", { name: "Edit Depth", exact: true })).toBeVisible();
  await expect(panel.getByRole("button", { name: "Edit Tile size", exact: true })).toBeVisible();
  await expect(panel.getByRole("button", { name: "Edit Rotation", exact: true })).toBeVisible();
  await expect(panel.locator('input[type="range"]')).toHaveCount(0);
  // Footer: Bake then Close on the right, note below.
  const bake = panel.getByRole("button", { name: "Bake", exact: true });
  const close = panel.getByRole("button", { name: "Close", exact: true });
  const note = panel.locator(".texture-note");
  const footer = await Promise.all([bake, close, note].map(box));
  const panelBox = await box(panel);
  expect(footer[0].x).toBeGreaterThan(panelBox.x + panelBox.width / 4);
  expect(footer[0].x).toBeLessThan(footer[1].x);
  expect(footer[1].x + footer[1].width).toBeGreaterThan(panelBox.x + panelBox.width - 30);
  expect(Math.abs(footer[0].y - footer[1].y)).toBeLessThan(2);
  expect(footer[2].y).toBeGreaterThanOrEqual(Math.max(footer[0].y + footer[0].height, footer[1].y + footer[1].height));
});

test("the View row offers Normal, Fast and Auto and Fast loads the active height image", async ({ page }) => {
  test.setTimeout(180_000);
  await openReady(page, `${repositoryRoot}${WINDOW_CASES[0].input}`);
  await openTextureTool(page, /tetra/i);
  const panel = texturePanel(page);
  const normal = panel.getByRole("button", { name: "Normal", exact: true });
  const fast = panel.getByRole("button", { name: "Fast", exact: true });
  const auto = panel.getByRole("checkbox", { name: "Auto", exact: true });
  await expect(normal).toHaveAttribute("aria-pressed", "true");
  await expect(fast).toHaveAttribute("aria-pressed", "false");
  await expect(auto).toBeChecked();
  await fast.click();
  await expect(fast).toHaveAttribute("aria-pressed", "true");
  await expect(normal).toHaveAttribute("aria-pressed", "false");
  await expect(viewport(page).locator("..")).toHaveAttribute("data-texture-fast-ready", "", { timeout: 60_000 });
  await auto.uncheck();
  await expect(auto).not.toBeChecked();
  await normal.click();
  await expect(normal).toHaveAttribute("aria-pressed", "true");
});

test("several layers: add, select, move, remove, drag reorder and undo names", async ({ page }) => {
  test.setTimeout(300_000);
  const work = fresh("texture-displacement", "layers");
  await openReady(page, `${repositoryRoot}${WINDOW_CASES[0].input}`);
  await openTextureTool(page, /tetra/i);
  const panel = texturePanel(page);
  const count = panel.locator(".texture-layer-count");
  await expect(count).toHaveText("1 / 8", { timeout: 60_000 });
  const add = panel.getByRole("button", { name: "Add layer", exact: true });
  await expect(add).toBeEnabled();
  await add.click();
  await expect(count).toHaveText("2 / 8", { timeout: 30_000 });
  const active = panel.locator(".texture-layer-card");
  const rows = panel.locator(".texture-layer-row");
  await expect(active.locator(".texture-layer-name")).toHaveText("Bark");
  await expect(rows).toHaveCount(1);
  await expect(rows.first()).toContainText("Grid");
  await expect(active.getByRole("button", { name: "Move up", exact: true })).toBeEnabled();
  await expect(active.getByRole("button", { name: "Move down", exact: true })).toBeDisabled();
  await active.getByRole("button", { name: "Move up", exact: true }).click();
  await expect(active.getByRole("button", { name: "Move up", exact: true })).toBeDisabled({ timeout: 30_000 });
  await expect(active.getByRole("button", { name: "Move down", exact: true })).toBeEnabled();
  const moved = `${work}moved.3mf`;
  await saveProjectAs(page, moved);
  const movedState = textureState(moved);
  expect(movedState.layers.sort((a, b) => a.slot - b.slot).map((layer) => layer.name)).toEqual(["Bark", "Grid"]);
  expect(movedState.options.active_slot).toBe(0);
  // Select the collapsed Grid row: it becomes the active card and active_slot follows it.
  await rows.first().click();
  await expect(active.locator(".texture-layer-name")).toHaveText("Grid", { timeout: 30_000 });
  const selected = `${work}selected.3mf`;
  await saveProjectAs(page, selected);
  expect(textureState(selected).options.active_slot).toBe(1);
  // Remove, then undo the remove ("Remove texture displacement layer").
  await active.getByRole("button", { name: "Remove this layer", exact: true }).click();
  await expect(count).toHaveText("1 / 8", { timeout: 30_000 });
  await panel.getByRole("heading", { name: "Texture displacement", exact: true }).click();
  await page.keyboard.press("Control+z");
  await expect(count).toHaveText("2 / 8", { timeout: 30_000 });
  await expect(panel.locator(".texture-layer-card .texture-layer-name")).toHaveText("Grid");
  // Drag the active layer onto the other row to reorder it back; undo name is the reorder one.
  const target = panel.locator(".texture-layer-row");
  await expect(target).toHaveCount(1);
  await active.locator(".texture-grip").dragTo(target.first());
  await expect(panel.locator(".texture-layer-card .texture-layer-name")).toHaveText("Grid");
  const orderAfterDrag = `${work}dragged.3mf`;
  await saveProjectAs(page, orderAfterDrag);
  expect(
    textureState(orderAfterDrag)
      .layers.sort((a, b) => a.slot - b.slot)
      .map((layer) => layer.name),
  ).toEqual(["Grid", "Bark"]);
  await panel.getByRole("heading", { name: "Texture displacement", exact: true }).click();
  await page.keyboard.press("Control+z");
  await expect
    .poll(
      async () => {
        const path = `${work}undo-drag.3mf`;
        await saveProjectAs(page, path);
        return textureState(path)
          .layers.sort((a, b) => a.slot - b.slot)
          .map((layer) => layer.name)
          .join(",");
      },
      { timeout: 30_000 },
    )
    .toBe("Bark,Grid");
  // Fill to eight layers: the button disables with the limit message.
  for (let layers = 2; layers < 8; layers += 1) {
    await add.click();
    await expect(count).toHaveText(`${layers + 1} / 8`, { timeout: 30_000 });
  }
  await expect(add).toBeDisabled();
  await expect(add).toHaveAttribute("title", "Maximum number of texture displacement layers reached.");
});

test("Enter on a collapsed row's Remove button removes only that layer", async ({ page }) => {
  test.setTimeout(180_000);
  const work = fresh("texture-displacement", "rowenter");
  await openReady(page, `${repositoryRoot}${WINDOW_CASES[0].input}`);
  await openTextureTool(page, /tetra/i);
  const panel = texturePanel(page);
  const add = panel.getByRole("button", { name: "Add layer", exact: true });
  await add.click();
  await expect(panel.locator(".texture-layer-count")).toHaveText("2 / 8", { timeout: 30_000 });
  await add.click();
  await expect(panel.locator(".texture-layer-count")).toHaveText("3 / 8", { timeout: 30_000 });
  const active = panel.locator(".texture-layer-card .texture-layer-name");
  await expect(active).toHaveText("Bark");
  const remove = panel
    .locator(".texture-layer-row")
    .first()
    .getByRole("button", { name: "Remove this layer", exact: true });
  await remove.focus();
  await page.keyboard.press("Enter");
  await expect(panel.locator(".texture-layer-count")).toHaveText("2 / 8", { timeout: 30_000 });
  await expect(active).toHaveText("Bark");
  const saved = `${work}removed.3mf`;
  await saveProjectAs(page, saved);
  expect(textureState(saved).options.active_slot).toBe(2);
});

test("More settings exposes the layer's advanced controls and saves them", async ({ page }) => {
  test.setTimeout(300_000);
  const work = fresh("texture-displacement", "more");
  await openReady(page, `${repositoryRoot}${WINDOW_CASES[0].input}`);
  await openTextureTool(page, /tetra/i);
  const panel = texturePanel(page);
  const more = panel.getByRole("button", { name: "More settings", exact: true });
  await expect(more).toBeVisible({ timeout: 60_000 });
  await expect(panel.getByRole("textbox", { name: "Midlevel", exact: true })).toHaveCount(0);
  await more.click();
  const fewer = panel.getByRole("button", { name: "Fewer settings", exact: true });
  await expect(fewer).toBeVisible();
  for (const label of ["Midlevel", "Smoothing", "Edge fade amount"])
    await expect(panel.getByRole("textbox", { name: label, exact: true })).toBeVisible();
  const edge = panel.getByRole("checkbox", { name: "Edge fade", exact: true });
  const edgeAmount = panel.getByRole("textbox", { name: "Edge fade amount", exact: true });
  await expect(edge).not.toBeChecked();
  await expect(edgeAmount).toBeDisabled();
  await edge.check();
  await expect(edgeAmount).toBeEnabled();
  await panel.getByRole("button", { name: "Edit Edge fade amount", exact: true }).click();
  await edgeAmount.fill("0.3");
  await edgeAmount.press("Enter");
  await expect(edgeAmount).toHaveValue("0.30");
  const invert = panel.getByRole("checkbox", { name: "Invert", exact: true });
  await invert.check();
  const tile = panel.getByRole("checkbox", { name: "Tile", exact: true });
  const repeat = panel.getByRole("button", { name: "Repeat", exact: true });
  const mirror = panel.getByRole("button", { name: "Mirrored repeat", exact: true });
  await expect(tile).toBeChecked();
  await expect(repeat).toHaveAttribute("aria-pressed", "true");
  await tile.uncheck();
  await expect(repeat).toBeDisabled();
  await expect(mirror).toBeDisabled();
  await expect(repeat).toHaveAttribute("title", "Turn Tile on to choose how the texture repeats.");
  await tile.check();
  await mirror.click();
  await expect(mirror).toHaveAttribute("aria-pressed", "true");
  const blend = panel.getByRole("combobox", { name: "Blend", exact: true });
  await expect(blend).toBeDisabled();
  await expect(blend).toHaveValue("0");
  await expect(blend).toHaveAttribute(
    "title",
    "The base layer has nothing beneath it to combine with, so it always adds.",
  );
  const setField = async (label: string, value: string) => {
    await panel.getByRole("button", { name: `Edit ${label}`, exact: true }).click();
    const field = panel.getByRole("textbox", { name: label, exact: true });
    await field.fill(value);
    await field.press("Enter");
  };
  const thumb = panel.locator(".texture-layer-card .texture-thumb img");
  const pictureSrc = await thumb.getAttribute("src");
  expect(pictureSrc).not.toBeNull();
  await setField("Smoothing", "0.25");
  await setField("Depth", "1.5");
  await setField("Midlevel", "2");
  await expect(thumb).toHaveAttribute("src", pictureSrc!);
  await expect(panel.getByText("Deep inward displacement may self-intersect.", { exact: true })).toBeVisible();
  const saved = `${work}advanced.3mf`;
  await saveProjectAs(page, saved);
  const layer = textureState(saved).layers[0]! as unknown as {
    midlevel: number;
    smoothing: number;
    edge_smoothing: boolean;
    edge_smoothing_amount: number;
    invert: boolean;
    tile_enabled: boolean;
    tile_method: number;
    blend_mode: number;
    depth_mm: number;
  };
  expect(layer.midlevel).toBeCloseTo(2, 4);
  expect(layer.smoothing).toBeCloseTo(0.25, 4);
  expect(layer.edge_smoothing).toBe(true);
  expect(layer.edge_smoothing_amount).toBeCloseTo(0.3, 4);
  expect(layer.invert).toBe(true);
  expect(layer.tile_enabled).toBe(true);
  expect(layer.tile_method).toBe(1);
  expect(layer.blend_mode).toBe(0);
  expect(layer.depth_mm).toBeCloseTo(1.5, 4);
  // A second layer can choose a blend mode; the first layer stays Add.
  await panel.getByRole("button", { name: "Add layer", exact: true }).click();
  await expect(panel.locator(".texture-layer-count")).toHaveText("2 / 8", { timeout: 30_000 });
  await panel.getByRole("button", { name: "More settings", exact: true }).click();
  const secondBlend = panel.getByRole("combobox", { name: "Blend", exact: true });
  await expect(secondBlend).toBeEnabled();
  await secondBlend.selectOption("4");
  const two = `${work}two.3mf`;
  await saveProjectAs(page, two);
  const layers = textureState(two).layers;
  expect(layers.find((item) => item.name === "Bark")?.slot).toBe(1);
  expect((layers.find((item) => item.slot === 1) as unknown as { blend_mode: number }).blend_mode).toBe(4);
});

test("Colors is disabled for a grey picture and drives Mix filaments, Mixed colors and Denoise", async ({ page }) => {
  test.setTimeout(300_000);
  const work = fresh("texture-displacement", "colors");
  await openReady(page, `${repositoryRoot}${WINDOW_CASES[0].input}`);
  await openTextureTool(page, /tetra/i);
  let panel = texturePanel(page);
  await panel.getByRole("button", { name: "More settings", exact: true }).click();
  const greyColors = panel.getByRole("checkbox", { name: "Colors", exact: true });
  await expect(greyColors).toBeDisabled();
  await expect(panel.getByText("Colors", { exact: true })).toHaveAttribute(
    "title",
    "This texture is a grayscale height map, so it has no colors to apply. Import a color image to use this.",
  );
  await expect(panel.getByRole("checkbox", { name: "Mix filaments", exact: true })).toHaveCount(0);
  // The coloured window project: Colors on, Mix filaments on, Mixed colors 8 and Denoise 2.
  await openReady(page, `${repositoryRoot}${WINDOW_CASES[2].input}`);
  await openTextureTool(page, /tetra/i);
  panel = texturePanel(page);
  await panel.getByRole("button", { name: "More settings", exact: true }).click();
  const colors = panel.getByRole("checkbox", { name: "Colors", exact: true });
  const mix = panel.getByRole("checkbox", { name: "Mix filaments", exact: true });
  const mixed = panel.getByRole("textbox", { name: "Mixed colors", exact: true });
  const denoise = panel.getByRole("textbox", { name: "Denoise", exact: true });
  await expect(colors).toBeEnabled();
  await expect(colors).toBeChecked();
  await expect(panel.getByText("Colors", { exact: true })).toHaveAttribute(
    "title",
    "Prints the painted area in the texture's colors as well as its relief. Each color is matched to the nearest of your loaded filaments; anything you did not paint keeps the object's own.",
  );
  await expect(mix).toBeChecked();
  await expect(mixed).toHaveValue("8");
  await expect(denoise).toHaveValue("2");
  await colors.uncheck();
  await expect(mix).toHaveCount(0);
  await expect(mixed).toHaveCount(0);
  await expect(denoise).toHaveCount(0);
  await colors.check();
  await expect(mix).toBeVisible();
  await mix.uncheck();
  await expect(mixed).toHaveCount(0);
  await expect(denoise).toBeVisible();
  await mix.check();
  await expect(mixed).toBeVisible();
  const setField = async (label: string, value: string) => {
    await panel.getByRole("button", { name: `Edit ${label}`, exact: true }).click();
    const field = panel.getByRole("textbox", { name: label, exact: true });
    await field.fill(value);
    await field.press("Enter");
  };
  await setField("Mixed colors", "4");
  await expect(mixed).toHaveValue("4");
  await setField("Denoise", "1");
  await expect(denoise).toHaveValue("1");
  await setField("Mixed colors", "99");
  await expect(mixed).toHaveValue("28");
  await setField("Mixed colors", "4");
  const saved = `${work}colours.3mf`;
  await saveProjectAs(page, saved);
  const state = textureState(saved);
  expect(state.layers[0]).toMatchObject({ color_enabled: true });
  expect(state.options).toMatchObject({ color_mix_enabled: true, color_mix_count: 4, color_despeckle: 1 });
  await colors.uncheck();
  const off = `${work}colours-off.3mf`;
  await saveProjectAs(page, off);
  expect(textureState(off).layers[0]).toMatchObject({ color_enabled: false });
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
  await panel.getByRole("button", { name: "Edit Depth", exact: true }).click();
  await panel.getByRole("textbox", { name: "Depth", exact: true }).fill("0.8");
  await panel.getByRole("textbox", { name: "Depth", exact: true }).press("Enter");
  await expect(panel.getByRole("textbox", { name: "Depth", exact: true })).toHaveValue("0.800 mm");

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

async function paintTopStroke(page: Page, start: [number, number], end: [number, number]) {
  const canvas = (await viewport(page).locator("canvas").boundingBox())!;
  await page.mouse.move(canvas.x + start[0], canvas.y + start[1]);
  await page.mouse.down();
  await page.mouse.move(canvas.x + end[0], canvas.y + end[1], { steps: 12 });
  await page.mouse.up();
}

async function cubeTopCorners(page: Page) {
  await expect
    .poll(async () => JSON.parse((await viewport(page).getAttribute("data-gizmo")) ?? "{}").mode)
    .toBe("textureDisplacement");
  const { corners } = JSON.parse((await viewport(page).getAttribute("data-gizmo"))!) as { corners: [number, number][] };
  return corners.slice(4);
}

async function newGridCube(page: Page) {
  const work = fresh("texture-displacement", "preview");
  await openReady(page, `${repositoryRoot}${WINDOW_CASES[0].window}`);
  await deleteAllObjects(page);
  await addCube(page);
  await openTextureTool(page, /Cube/);
  const panel = texturePanel(page);
  await expect(panel.getByRole("button", { name: "Bark", exact: true })).toBeVisible({ timeout: 60_000 });
  await panel.getByRole("button", { name: "Bark", exact: true }).click();
  const picker = panel.getByRole("dialog", { name: "Choose a texture", exact: true });
  await picker.getByRole("button", { name: "Grid", exact: true }).click();
  await expect(picker).toHaveCount(0);
  await panel.getByRole("button", { name: "Edit Depth", exact: true }).click();
  await panel.getByRole("textbox", { name: "Depth", exact: true }).fill("0.8");
  await panel.getByRole("textbox", { name: "Depth", exact: true }).press("Enter");
  await expect(panel.getByRole("textbox", { name: "Depth", exact: true })).toHaveValue("0.800 mm");
  return { work, panel };
}

test("the Normal preview shows the original's full-resolution mesh", async ({ page }) => {
  test.setTimeout(180_000);
  await openReady(page, `${repositoryRoot}${WINDOW_CASES[0].input}`);
  await openTextureTool(page, /tetra/i);
  const view = viewport(page).locator("..");
  await expect(view).toHaveAttribute("data-texture-preview", /"parts":\[/, { timeout: 120_000 });
  const preview = await previewProbe(page);
  expect(preview).not.toBeNull();
  expect(preview!.parts.length).toBeGreaterThan(0);
  expect(preview!.parts[0]!.triangles).toBe(229376);
});

test("a new stroke during a running preview is not lost", async ({ page }) => {
  test.setTimeout(600_000);
  const { work, panel } = await newGridCube(page);
  const top = await cubeTopCorners(page);
  const centre: [number, number] = [
    top.reduce((sum, point) => sum + point[0], 0) / top.length,
    top.reduce((sum, point) => sum + point[1], 0) / top.length,
  ];
  const firstEnd: [number, number] = [centre[0] * 0.7 + top[3][0] * 0.3, centre[1] * 0.7 + top[3][1] * 0.3];
  await paintTopStroke(page, centre, firstEnd);
  const view = viewport(page).locator("..");
  await expect(view).toHaveAttribute("data-texture-preview", /"parts":\[/, { timeout: 120_000 });
  const before = `${work}before.3mf`;
  await saveProjectAs(page, before);
  const paintedBefore = paintTextureState(before);
  expect(paintedBefore.length).toBeGreaterThan(0);
  // Change Depth: updateTextureLayer starts a fresh Normal preview, then paint another corner immediately.
  await panel.getByRole("button", { name: "Edit Depth", exact: true }).click();
  await panel.getByRole("textbox", { name: "Depth", exact: true }).fill("0.9");
  await panel.getByRole("textbox", { name: "Depth", exact: true }).press("Enter");
  await expect(view).toHaveAttribute("data-texture-previewing", "", { timeout: 10_000 });
  const other: [number, number] = [top[2][0] * 0.8 + centre[0] * 0.2, top[2][1] * 0.8 + centre[1] * 0.2];
  const otherEnd: [number, number] = [top[1][0] * 0.8 + centre[0] * 0.2, top[1][1] * 0.8 + centre[1] * 0.2];
  await paintTopStroke(page, other, otherEnd);
  await expect(panel.getByRole("button", { name: "Erase whole model", exact: true })).toBeEnabled({ timeout: 30_000 });
  const after = `${work}after.3mf`;
  await expect
    .poll(
      async () => {
        await saveProjectAs(page, after);
        return paintTextureState(after) !== paintedBefore;
      },
      { timeout: 60_000, intervals: [300, 600, 1000] },
    )
    .toBe(true);
  await expect(view).not.toHaveAttribute("data-texture-previewing", "");
  await expect(view).toHaveAttribute("data-texture-preview", /"parts":\[/);
});

test("Auto off holds the preview during a Depth drag and rebuilds once on release", async ({ page }) => {
  test.setTimeout(180_000);
  await openReady(page, `${repositoryRoot}${WINDOW_CASES[0].input}`);
  await openTextureTool(page, /tetra/i);
  const panel = texturePanel(page);
  const view = viewport(page).locator("..");
  await expect(view).toHaveAttribute("data-texture-preview", /"parts":\[/, { timeout: 120_000 });
  await panel.getByRole("checkbox", { name: "Auto", exact: true }).uncheck();
  await expect(panel.getByRole("checkbox", { name: "Auto", exact: true })).not.toBeChecked();
  await page.evaluate(() => {
    const element = document.querySelector(".viewport")!;
    const w = window as unknown as { previewSeen?: { count: number; observer: MutationObserver } };
    const state = { count: 0, observer: null as unknown as MutationObserver };
    state.observer = new MutationObserver(() => {
      if (element.hasAttribute("data-texture-previewing")) state.count += 1;
    });
    state.observer.observe(element, { attributes: true, attributeFilter: ["data-texture-previewing"] });
    w.previewSeen = state;
  });
  const depth = panel.getByRole("textbox", { name: "Depth", exact: true });
  const box = (await depth.boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2 + 30, box.y + box.height / 2, { steps: 6 });
  await page.mouse.up();
  await expect
    .poll(
      async () =>
        page.evaluate(() => {
          const w = window as unknown as { previewSeen: { count: number } };
          return w.previewSeen.count;
        }),
      { timeout: 120_000, intervals: [10, 20, 50] },
    )
    .toBe(1);
  await expect(view).not.toHaveAttribute("data-texture-previewing", "");
  const seen = await page.evaluate(() => {
    const w = window as unknown as { previewSeen?: { count: number; observer: MutationObserver } };
    w.previewSeen?.observer.disconnect();
    return w.previewSeen?.count ?? 0;
  });
  expect(seen).toBe(1);
});

test("two user pictures with the same file name refresh the thumbnail and the Fast height map", async ({ page }) => {
  test.setTimeout(240_000);
  const work = fresh("texture-displacement", "samephoto");
  await openReady(page, `${repositoryRoot}${WINDOW_CASES[0].input}`);
  await openTextureTool(page, /tetra/i);
  const panel = texturePanel(page);
  await panel.getByRole("button", { name: "Fast", exact: true }).click();
  const view = viewport(page).locator("..");
  await expect(view).toHaveAttribute("data-texture-fast-ready", "", { timeout: 60_000 });
  await page.evaluate(() => {
    const state = { images: 0 };
    (window as unknown as { textureImageProbe: typeof state }).textureImageProbe = state;
    const post = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function (this: Worker, ...args: unknown[]) {
      const message = args[0];
      if (message && typeof message === "object" && (message as { kind?: string }).kind === "platerTextureLayerImage")
        state.images += 1;
      return Reflect.apply(post, this, args);
    } as typeof Worker.prototype.postMessage;
  });
  const images = () =>
    page.evaluate(() => (window as unknown as { textureImageProbe: { images: number } }).textureImageProbe.images);
  const thumb = panel.locator(".texture-layer-card .texture-thumb img");
  const firstSrc = (await thumb.getAttribute("src"))!;
  expect(firstSrc).toBeTruthy();
  const pick = async (bytes: Buffer) => {
    await panel.getByRole("button", { name: "Pick a different image for this layer", exact: true }).first().click();
    const picker = panel.getByRole("dialog", { name: "Choose a texture", exact: true });
    await expect(picker).toBeVisible();
    await picker
      .locator('input[type="file"]')
      .setInputFiles({ name: "photo.png", mimeType: "image/png", buffer: bytes });
    await expect(picker).toHaveCount(0, { timeout: 30_000 });
  };
  const grid = readFileSync(`${repositoryRoot}web/app/dist/textures/displacement/Grid.png`);
  const bark = readFileSync(`${repositoryRoot}web/app/dist/textures/displacement/Bark.png`);
  const before = await images();
  await pick(grid);
  await expect.poll(() => thumb.getAttribute("src"), { timeout: 30_000 }).not.toBe(firstSrc);
  const firstPhoto = (await thumb.getAttribute("src"))!;
  await expect.poll(images, { timeout: 30_000 }).toBeGreaterThan(before);
  const firstSaved = `${work}first.3mf`;
  await saveProjectAs(page, firstSaved);
  const afterFirst = await images();
  await pick(bark);
  await expect.poll(() => thumb.getAttribute("src"), { timeout: 30_000 }).not.toBe(firstPhoto);
  await expect.poll(images, { timeout: 30_000 }).toBeGreaterThan(afterFirst);
  const secondPhoto = (await thumb.getAttribute("src"))!;
  const secondSaved = `${work}second.3mf`;
  await saveProjectAs(page, secondSaved);
  const texturePng = (path: string) => {
    const files = archive(path);
    const name = Object.keys(files).find(
      (candidate) => candidate.startsWith("Metadata/texture_displacement/") && candidate.endsWith(".png"),
    )!;
    return Buffer.from(files[name]!);
  };
  expect(texturePng(secondSaved).equals(texturePng(firstSaved))).toBe(false);
  await panel.getByRole("heading", { name: "Texture displacement", exact: true }).click();
  await page.keyboard.press("Control+z");
  await expect.poll(() => thumb.getAttribute("src"), { timeout: 30_000 }).not.toBe(secondPhoto);
  const undoneSaved = `${work}undone.3mf`;
  await expect
    .poll(
      async () => {
        await saveProjectAs(page, undoneSaved);
        return texturePng(undoneSaved).equals(texturePng(firstSaved));
      },
      { timeout: 30_000 },
    )
    .toBe(true);
});

test("the footer stays visible and uncovered with More settings open at desktop and phone sizes", async ({ page }) => {
  test.setTimeout(180_000);
  await page.setViewportSize({ width: 1600, height: 900 });
  await openReady(page, `${repositoryRoot}${WINDOW_CASES[0].input}`);
  await openTextureTool(page, /tetra/i);
  const panel = texturePanel(page);
  await panel.getByRole("button", { name: "More settings", exact: true }).click();
  await expect(panel.getByRole("button", { name: "Fewer settings", exact: true })).toBeVisible();
  for (const size of [
    { name: "desktop", width: 1600, height: 900 },
    { name: "phone", width: 390, height: 844 },
  ]) {
    await page.setViewportSize({ width: size.width, height: size.height });
    for (const name of ["Bake", "Close"]) {
      const button = panel.getByRole("button", { name, exact: true });
      await expect(button).toBeVisible();
      const box = (await button.boundingBox())!;
      expect(box.y, `${size.name} ${name} top`).toBeGreaterThanOrEqual(0);
      expect(box.y + box.height, `${size.name} ${name} bottom`).toBeLessThanOrEqual(size.height);
      const hit = await button.evaluate(
        (element, point) => {
          const found = document.elementFromPoint(point.x, point.y);
          return found === element || element.contains(found);
        },
        { x: box.x + box.width / 2, y: box.y + box.height / 2 },
      );
      expect(hit, `${size.name} ${name} centre must hit the button`).toBe(true);
    }
  }
});

test("Mapping chooses the four working projections and captures the current view for From view", async ({ page }) => {
  test.setTimeout(300_000);
  const work = fresh("texture-displacement", "mapping");
  await openReady(page, `${repositoryRoot}${WINDOW_CASES[0].input}`);
  await openTextureTool(page, /tetra/i);
  const panel = texturePanel(page);
  await panel.getByRole("button", { name: "More settings", exact: true }).click();
  const mapping = panel.getByRole("group", { name: "Mapping", exact: true });
  for (const name of ["Triplanar (blended)", "Cylindrical", "Spherical", "From view"])
    await expect(mapping.getByRole("button", { name, exact: true })).toBeVisible();
  await mapping.getByRole("button", { name: "Cylindrical", exact: true }).click();
  const saved = `${work}cyl.3mf`;
  await saveProjectAs(page, saved);
  expect((textureState(saved).layers[0] as unknown as { projection_method: number }).projection_method).toBe(1);
  await mapping.getByRole("button", { name: "From view", exact: true }).click();
  await expect(panel.getByRole("button", { name: "Capture current view", exact: true })).toBeVisible();
  await panel.getByRole("button", { name: "Capture current view", exact: true }).click();
  await expect(panel.getByRole("checkbox", { name: "Project only on visible", exact: true })).toBeVisible();
  const fromView = `${work}view.3mf`;
  await saveProjectAs(page, fromView);
  const layer = textureState(fromView).layers[0] as unknown as {
    projection_method: number;
    view_project_right: number[];
    view_project_up: number[];
  };
  expect(layer.projection_method).toBe(4);
  expect(layer.view_project_right).toHaveLength(3);
  expect(layer.view_project_up).toHaveLength(3);
  expect(Math.abs(layer.view_project_up[2] ?? 0)).toBeGreaterThan(0.1);
});

test("Face and Connected area switch the paint tool and show the angle threshold", async ({ page }) => {
  test.setTimeout(180_000);
  await openReady(page, `${repositoryRoot}${WINDOW_CASES[0].input}`);
  await openTextureTool(page, /tetra/i);
  const panel = texturePanel(page);
  const brush = panel.getByRole("button", { name: "Brush", exact: true });
  const face = panel.getByRole("button", { name: "Face", exact: true });
  const area = panel.getByRole("button", { name: "Connected area", exact: true });
  await expect(brush).toBeVisible({ timeout: 60_000 });
  await expect(brush).toHaveAttribute("aria-pressed", "true");
  await expect(panel.getByRole("textbox", { name: "Brush size", exact: true })).toBeVisible();
  await face.click();
  await expect(face).toHaveAttribute("aria-pressed", "true");
  await expect(panel.getByRole("textbox", { name: "Brush size", exact: true })).toHaveCount(0);
  await area.click();
  await expect(area).toHaveAttribute("aria-pressed", "true");
  const angle = panel.getByRole("textbox", { name: "Angle threshold", exact: true });
  await expect(angle).toHaveValue("30°");
  await expect(angle.locator("..")).toHaveAttribute(
    "title",
    "Angle threshold - the fill stops at edges sharper than this",
  );
  await brush.click();
  await expect(panel.getByRole("textbox", { name: "Brush size", exact: true })).toBeVisible();
  await expect(panel.getByRole("textbox", { name: "Angle threshold", exact: true })).toHaveCount(0);
});

test("Project only on visible paints the visible faces of the tetra", async ({ page }) => {
  test.setTimeout(180_000);
  const work = fresh("texture-displacement", "visible");
  await openReady(page, `${repositoryRoot}${WINDOW_CASES[0].input}`);
  await openTextureTool(page, /tetra/i);
  const panel = texturePanel(page);
  await panel.getByRole("button", { name: "More settings", exact: true }).click();
  await panel.getByRole("button", { name: "From view", exact: true }).click();
  const visible = panel.getByRole("checkbox", { name: "Project only on visible", exact: true });
  await expect(visible).toBeVisible({ timeout: 60_000 });
  await visible.check();
  await expect(panel.getByRole("button", { name: "Erase whole model", exact: true })).toBeEnabled({ timeout: 60_000 });
  const saved = `${work}visible.3mf`;
  await saveProjectAs(page, saved);
  expect(paintTextureState(saved).length).toBeGreaterThan(0);
});

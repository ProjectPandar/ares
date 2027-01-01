// Color Painting's brush (GLGizmoMmuSegmentation.cpp on GLGizmoPainterBase.cpp): the Filaments row (:440-466), the
// Triangle and Fill tools (:582-622) through TriangleSelector::bucket_fill_select_triangles and
// seed_fill_apply_on_triangles, Shift erase, and Erase all (:666-683). The expected codes are what the Native GUI
// saves for the same presses on the painted beam.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import {
  expectNativeSlice,
  fresh,
  openPainted,
  openRemap,
  PAINTED,
  panel,
  saveProject,
  sliceAndExport,
  status,
  triangles,
  usedFilaments,
} from "./colourPaintingProject";
import { test } from "./failureDiagnostics";
import { pixel, type Point } from "./pixels";
import { shownTab } from "./shownTab";

const CUBE = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
const filament = (page: Page, slot: number) =>
  panel(page)
    .getByRole("group", { name: "Filaments", exact: true })
    .getByRole("button", { name: `Filament ${slot}`, exact: true });
const tool = (page: Page, name: string) =>
  panel(page).getByRole("group", { name: "Tool type", exact: true }).getByRole("button", { name, exact: true });
const eraseAll = (page: Page) => panel(page).getByRole("button", { name: "Erase all", exact: true });
const filaments = (page: Page) => panel(page).getByRole("group", { name: "Filaments", exact: true });
const viewport = (page: Page) => shownTab(page).getByTestId("viewport");

async function openColorPainting(page: Page) {
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "two-region-prism" }).first().click();
  await page
    .getByRole("toolbar", { name: "Gizmos" })
    .getByRole("button", { name: "Color Painting", exact: true })
    .click();
  await expect(panel(page)).toBeVisible();
}

async function addFilaments(page: Page, count: number) {
  const add = page.getByRole("button", { name: "Add one filament", exact: true });
  for (let index = 0; index < count; index += 1) await add.click();
}

/**
 * The screen centres of the base part's top triangles. Color Painting publishes the selected instance's bounding box
 * corners, corner `i` taking the maximum x, y and z for bits 0, 1 and 2. The box is the base part, a 20 mm cube
 * with height 10 whose top face is mesh triangle 2, corners (20, 20) (0, 0) (20, 0), and mesh triangle 3, corners
 * (0, 20) (0, 0) (20, 20). The centre of a projected triangle projects back inside it.
 */
async function topTriangles(page: Page): Promise<Record<2 | 3, Point>> {
  await expect
    .poll(async () => JSON.parse((await viewport(page).getAttribute("data-gizmo")) ?? "{}").mode)
    .toBe("mmuSegmentation");
  const { corners } = JSON.parse((await viewport(page).getAttribute("data-gizmo"))!) as { corners: Point[] };
  const centre = (...indices: number[]): Point =>
    [0, 1].map((axis) => indices.reduce((sum, index) => sum + corners[index][axis], 0) / indices.length) as Point;
  return { 2: centre(7, 4, 5), 3: centre(6, 4, 7) };
}

/** A left press on the canvas at `point`, with Shift held when `erase`. */
async function press(page: Page, [x, y]: Point, erase = false) {
  const canvas = (await viewport(page).locator("canvas").boundingBox())!;
  if (erase) await page.keyboard.down("Shift");
  await page.mouse.click(canvas.x + x, canvas.y + y);
  if (erase) await page.keyboard.up("Shift");
}

/** The fixture's triangles with base part triangles `painted` (model-file order) painted `code`. */
const paintedTriangles = (painted: number[], code: string) =>
  triangles(PAINTED).map((triangle, index) =>
    painted.includes(index) ? triangle.replace("/>", ` paint_color="${code}"/>`) : triangle,
  );

test("Fill paints the whole flat top face with the picked filament, saves and slices like OrcaSlicer, one undo step", async ({
  page,
}) => {
  test.setTimeout(600_000);
  const work = fresh("colour-brush", "fill");
  await openPainted(page);
  await openRemap(page);
  const top = await topTriangles(page);
  const unpainted = await pixel(page, top[2]);

  await filament(page, 2).click();
  await expect(filament(page, 2)).toHaveAttribute("aria-pressed", "true");
  await tool(page, "Fill").click();
  await press(page, top[2]);
  // The walk crosses the diagonal into the coplanar triangle and stops at the 90° edges (TriangleSelector.cpp:547-618).
  await expect.poll(() => pixel(page, top[2])).not.toBe(unpainted);
  expect(await pixel(page, top[3])).toBe(await pixel(page, top[2]));
  expect(await usedFilaments(page)).toEqual([1, 2]);

  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  expect(triangles(saved)).toEqual(paintedTriangles([2, 3], "8"));
  const capture = `${work}browser.gcode`;
  await sliceAndExport(page, capture);
  expectNativeSlice(capture, saved);

  // A press takes one snapshot (GLGizmoPainterBase.cpp:1026-1036).
  await page.keyboard.press("Control+z");
  await expect.poll(() => pixel(page, top[2])).toBe(unpainted);
  const undone = `${work}undone.3mf`;
  await saveProject(page, undone);
  expect(triangles(undone)).toEqual(triangles(PAINTED));
});

test("Triangle paints only the pressed triangle and slices like OrcaSlicer; Shift with a press erases it", async ({
  page,
}) => {
  test.setTimeout(600_000);
  const work = fresh("colour-brush", "triangle");
  await openPainted(page);
  await openRemap(page);
  const top = await topTriangles(page);
  // The lighting differs across the face by a unit, so each triangle keeps its own unpainted pixel.
  const unpainted = { 2: await pixel(page, top[2]), 3: await pixel(page, top[3]) };

  await filament(page, 2).click();
  await tool(page, "Triangle").click();
  await press(page, top[3]);
  await expect.poll(() => pixel(page, top[3])).not.toBe(unpainted[3]);
  expect(await pixel(page, top[2])).toBe(unpainted[2]);

  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  expect(triangles(saved)).toEqual(paintedTriangles([3], "8"));
  const capture = `${work}browser.gcode`;
  await sliceAndExport(page, capture);
  expectNativeSlice(capture, saved);

  // Showing the Preview closed the gizmo (Plater.cpp:12788-12792); the object stays selected.
  await page
    .getByRole("toolbar", { name: "Gizmos" })
    .getByRole("button", { name: "Color Painting", exact: true })
    .click();
  await expect(panel(page)).toBeVisible();
  // Shift paints state NONE (GLGizmoPainterBase.cpp:905-925), which leaves an unpainted, unsplit triangle.
  await press(page, top[3], true);
  await expect.poll(() => pixel(page, top[3])).toBe(unpainted[3]);
  const erased = `${work}erased.3mf`;
  await saveProject(page, erased);
  expect(triangles(erased)).toEqual(triangles(PAINTED));
});

test("Erase all clears both parts' paint, disables itself and slices like OrcaSlicer with filament 1 only", async ({
  page,
}) => {
  test.setTimeout(600_000);
  const work = fresh("colour-brush", "erase-all");
  await openPainted(page);
  await openRemap(page);
  await expect(eraseAll(page)).toBeEnabled();

  await eraseAll(page).click();
  await expect(eraseAll(page)).toBeDisabled();
  await expect.poll(() => usedFilaments(page)).toEqual([1]);

  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  expect(triangles(saved)).toEqual(triangles(PAINTED).map((triangle) => triangle.replace(/ paint_color="[^"]*"/, "")));
  const capture = `${work}browser.gcode`;
  await sliceAndExport(page, capture);
  expect(readFileSync(capture, "utf8")).not.toMatch(/^T1\b/m);
  expectNativeSlice(capture, saved);
});

test("Filament 17 paints state 17, saves with the extended nibble and slices like OrcaSlicer", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("colour-brush", "eighteen-filaments");
  await openPainted(page);
  await addFilaments(page, 15);
  await openColorPainting(page);
  await expect(filaments(page).getByRole("button")).toHaveCount(17);
  const top = await topTriangles(page);
  const unpainted = await pixel(page, top[3]);

  await filament(page, 17).click();
  await expect(filament(page, 17)).toHaveAttribute("aria-pressed", "true");
  await tool(page, "Triangle").click();
  await press(page, top[3]);
  await expect.poll(() => pixel(page, top[3])).not.toBe(unpainted);

  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  // State 17 is the extended nibble encoding: 0b1100 followed by 17 - 3 = 14 (0xE).
  expect(triangles(saved)).toEqual(paintedTriangles([3], "EC"));
  const capture = `${work}browser.gcode`;
  await sliceAndExport(page, capture);
  expectNativeSlice(capture, saved);
});

test("The Filaments row stops at 32 and opening shows the limit notice above 32 filaments", async ({ page }) => {
  test.setTimeout(600_000);
  await openPainted(page);
  await addFilaments(page, 31);
  await openColorPainting(page);
  await expect(filaments(page).getByRole("button")).toHaveCount(32);
  await expect(filament(page, 32)).toBeVisible();
  await expect(filament(page, 33)).toHaveCount(0);
  await expect(panel(page).getByRole("status")).toHaveText(
    "Filament count exceeds the maximum number that painting tool supports. Only the first 32 filaments will be available in painting tool.",
  );
});

test("An open Color Painting panel follows filament list changes and resets an out-of-range brush filament", async ({
  page,
}) => {
  test.setTimeout(600_000);
  await openPainted(page);
  await addFilaments(page, 2);
  await openColorPainting(page);
  await expect(filaments(page).getByRole("button")).toHaveCount(4);

  await filament(page, 4).click();
  await expect(filament(page, 4)).toHaveAttribute("aria-pressed", "true");
  await page.getByRole("button", { name: "Remove last filament", exact: true }).click();
  await expect(filaments(page).getByRole("button")).toHaveCount(3);
  await expect(filament(page, 4)).toHaveCount(0);
  await expect(filament(page, 1)).toHaveAttribute("aria-pressed", "true");

  await filament(page, 2).click();
  await expect(filament(page, 2)).toHaveAttribute("aria-pressed", "true");
  await addFilaments(page, 1);
  await expect(filaments(page).getByRole("button")).toHaveCount(4);
  await expect(filament(page, 2)).toHaveAttribute("aria-pressed", "true");
});

test("A project made from an STL offers Color Painting once it has two filaments", async ({ page }) => {
  test.setTimeout(300_000);
  const work = fresh("colour-brush", "stl");
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(CUBE);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
  const gizmo = page
    .getByRole("toolbar", { name: "Gizmos" })
    .getByRole("button", { name: "Color Painting", exact: true });
  // GLGizmoMmuSegmentation::on_is_selectable (GLGizmoMmuSegmentation.cpp:84-88): more than one filament.
  await expect(gizmo).toHaveCount(0);
  await addFilaments(page, 1);
  await expect(page.getByTestId("filament-swatch-2")).toBeVisible();
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "cube10" }).first().click();
  await expect(gizmo).toBeVisible();
  await gizmo.click();
  await expect(filaments(page).getByRole("button")).toHaveCount(2);

  const top = await topTriangles(page);
  await filament(page, 2).click();
  await tool(page, "Fill").click();
  await press(page, top[2]);
  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  expect(triangles(saved).filter((triangle) => triangle.includes('paint_color="8"'))).toHaveLength(2);
});

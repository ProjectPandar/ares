// One fast Fill drag crossing three model parts stores every part under one edit and slices like OrcaSlicer
// (`GLGizmoPainterBase.cpp:882-965`, `GLGizmoFdmSupports.cpp:599-620`).
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { fresh, panel, saveProject, sliceAndExport, triangles } from "./colourPaintingProject";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

type Point = [number, number];
const THREE_BARS = `${fileURLToPath(new URL("../../", import.meta.url))}tests/parity/painted-beam/three-bars.3mf`;
const viewport = (page: Page) => shownTab(page).getByTestId("viewport");

async function openThreeBars(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Creality models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(THREE_BARS);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "three-bars" }).first().click();
  await page
    .getByRole("toolbar", { name: "Gizmos" })
    .getByRole("button", { name: "Color Painting", exact: true })
    .click();
  await expect(panel(page)).toBeVisible();
}

/** Screen points of the three top-face centres from the painted gizmo's bounding box corners. */
async function topCentres(page: Page): Promise<Point[]> {
  await expect
    .poll(async () => JSON.parse((await viewport(page).getAttribute("data-gizmo")) ?? "{}").mode)
    .toBe("mmuSegmentation");
  const { corners } = JSON.parse((await viewport(page).getAttribute("data-gizmo"))!) as { corners: Point[] };
  const mid = (a: Point, b: Point): Point => [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
  const left = mid(corners[4], corners[6]);
  const right = mid(corners[5], corners[7]);
  return [0.24, 0.5, 0.76].map((t): Point => [left[0] + (right[0] - left[0]) * t, left[1] + (right[1] - left[1]) * t]);
}

const filled = (list: string[]) => list.map((triangle) => triangle.replace("/>", ' paint_color="8"/>'));

test("One fast Fill drag paints all three parts, one undo clears them and the slice sees them", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("three-bars", "drag");
  await openThreeBars(page);
  const [left, middle, right] = await topCentres(page);
  const canvas = (await viewport(page).locator("canvas").boundingBox())!;
  await panel(page)
    .getByRole("group", { name: "Filaments", exact: true })
    .getByRole("button", { name: "Filament 2", exact: true })
    .click();
  await panel(page)
    .getByRole("group", { name: "Tool type", exact: true })
    .getByRole("button", { name: "Fill", exact: true })
    .click();
  await page.mouse.move(canvas.x + left[0], canvas.y + left[1]);
  await page.mouse.down();
  await page.mouse.move(canvas.x + middle[0], canvas.y + middle[1]);
  await page.mouse.move(canvas.x + right[0], canvas.y + right[1]);
  await page.mouse.up();

  const saved = `${work}saved.3mf`;
  const initial = triangles(THREE_BARS);
  const expected = [...initial];
  for (const index of [2, 3, 14, 15, 26, 27]) expected[index] = filled([initial[index]])[0];
  await expect
    .poll(async () => {
      await saveProject(page, saved);
      return triangles(saved);
    })
    .toEqual(expected);
  const capture = `${work}browser.gcode`;
  await sliceAndExport(page, capture);
  expect(readFileSync(capture, "utf8")).toMatch(/^T1\b/m);

  // Slicing closed the gizmo; one undo removes the whole stroke and reopens its tool.
  await page.keyboard.press("Control+z");
  await expect(panel(page)).toBeVisible();
  const undone = `${work}undone.3mf`;
  await expect
    .poll(async () => {
      await saveProject(page, undone);
      return triangles(undone);
    })
    .toEqual(initial);
  await page.keyboard.press("Control+y");
  const redone = `${work}redone.3mf`;
  await expect
    .poll(async () => {
      await saveProject(page, redone);
      return triangles(redone);
    })
    .toEqual(expected);
});

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import { poll, viewport } from "./measureFixture";
import { project, setView } from "./groupTransformPointer";

const root = fileURLToPath(new URL("../../", import.meta.url));
const fixture = readFileSync(`${root}tests/parity/plater-shading/selection-cylinder.3mf`);
const partsFixture = readFileSync(`${root}tests/parity/plater-shading/selection-parts.3mf`);
const coords = (page: Page) => page.getByRole("combobox", { name: "Coordinate system" });
const c = Math.SQRT1_2;
const rotation = [
  [1, 0, 0],
  [0, c, -c],
  [0, c, c],
];
const translate = [110, 110, 4.9];
const cylinder = Array.from({ length: 16 }, (_, index) => {
  const z = index < 8 ? -5 : 5;
  const angle = (2 * Math.PI * (index % 8)) / 8;
  return [5 * Math.cos(angle), 5 * Math.sin(angle), z];
});
const worldPoints = cylinder.map((v) => {
  const r = rotation.map((row) => row[0] * v[0] + row[1] * v[1] + row[2] * v[2]);
  return r.map((value, axis) => value + translate[axis]);
});

function expectedCorners(axes: number[][], points = worldPoints): number[] {
  const projected = points.map((p) => axes.map((axis) => axis[0] * p[0] + axis[1] * p[1] + axis[2] * p[2]));
  const min = [0, 1, 2].map((axis) => Math.min(...projected.map((p) => p[axis])));
  const max = [0, 1, 2].map((axis) => Math.max(...projected.map((p) => p[axis])));
  const centerLocal = [0, 1, 2].map((axis) => (min[axis] + max[axis]) / 2);
  const center = [0, 1, 2].map((row) => axes.reduce((sum, axis, i) => sum + axis[row] * centerLocal[i], 0));
  const corners: number[] = [];
  for (let index = 0; index < 8; index += 1) {
    const local = [0, 1, 2].map((axis) => (index & (1 << axis) ? max[axis] : min[axis]) - centerLocal[axis]);
    corners.push(...[0, 1, 2].map((row) => center[row] + axes.reduce((sum, axis, i) => sum + axis[row] * local[i], 0)));
  }
  return corners;
}

async function projBox(page: Page) {
  const raw = await viewport(page).getAttribute("data-selection-box");
  if (!raw) return null;
  const corners = JSON.parse(raw) as number[];
  return corners;
}

function sortedTriples(values: number[]) {
  const triples: number[][] = [];
  for (let i = 0; i < values.length; i += 3) triples.push([values[i], values[i + 1], values[i + 2]]);
  return triples.sort((a, b) => a[0] - b[0] || a[1] - b[1] || a[2] - b[2]);
}

async function expectBox(page: Page, expected: number[]) {
  await expect
    .poll(async () => {
      const raw = await projBox(page);
      if (!raw) return Infinity;
      const actual = sortedTriples(raw);
      const want = sortedTriples(expected);
      return Math.max(...actual.flatMap((p, i) => p.map((v, axis) => Math.abs(v - want[i][axis]))));
    }, "selection box corners match the convex hull extremes")
    .toBeLessThan(1e-3);
}

test("the selection box uses the transformed convex hull vertices and follows a drag", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  await importAppFixture(page, "selection-cylinder.3mf", new Uint8Array(fixture));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(1);
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  await expectBox(
    page,
    expectedCorners([
      [1, 0, 0],
      [0, 1, 0],
      [0, 0, 1],
    ]),
  );
  await coords(page).selectOption("object");
  await expectBox(
    page,
    expectedCorners([
      [1, 0, 0],
      [0, 1, 0],
      [0, 0, 1],
    ]),
  );
  await coords(page).selectOption("world");
  await page.getByRole("button", { name: "Fit camera to scene or selected object." }).click();
  await poll(async () => viewport(page).getAttribute("data-drawing")).toBe(null);
  await setView(page, "Top");
  const start = await project(page, [110, 110, 4.9]);
  const end = await project(page, [125, 110, 4.9]);
  const before = await projBox(page);
  const box = (await viewport(page).locator("canvas").boundingBox())!;
  await page.mouse.move(box.x + start[0], box.y + start[1]);
  await page.mouse.down();
  await page.mouse.move(box.x + end[0], box.y + end[1], { steps: 8 });
  await poll(async () => viewport(page).getAttribute("data-drawing")).toBe(null);
  const moved = JSON.parse((await viewport(page).getAttribute("data-selection-box")) ?? "null") as number[] | null;
  // During the drag the preview matrix is the committed transform; only the hull corners are expected.
  const preview = JSON.parse((await viewport(page).locator("canvas").getAttribute("data-drag-matrix")) ?? "null") as
    number[] | null;
  await page.mouse.up();
  expect(preview, "drag preview matrix").not.toBeNull();
  expect(moved, "box during drag").not.toBeNull();
  expect(sortedTriples(moved!)[0][0]).toBeGreaterThan(sortedTriples(before!)[0][0] + 1);
});

test("Object coordinates use the instance axes and the hull centre for one selected part", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  await importAppFixture(page, "selection-parts.3mf", new Uint8Array(partsFixture));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(1);
  const object = page.getByTestId("object-list").locator(".object-row:not(.plate-row)").first();
  await object.getByRole("button", { name: "Toggle parts" }).click();
  await page
    .getByTestId("object-list")
    .locator(".object-row.object-part")
    .filter({ hasText: "turned-part" })
    .first()
    .click();
  await coords(page).selectOption("object");
  const a15 = (15 * Math.PI) / 180;
  const a30 = (30 * Math.PI) / 180;
  const [c15, s15, c30, s30] = [Math.cos(a15), Math.sin(a15), Math.cos(a30), Math.sin(a30)];
  const points = cylinder.map((v) => {
    const p = [c30 * v[0] - s30 * v[1] + 18, s30 * v[0] + c30 * v[1] + 6, v[2]];
    return [c15 * p[0] - s15 * p[1] + 110, s15 * p[0] + c15 * p[1] + 110, p[2] + 5];
  });
  await expectBox(
    page,
    expectedCorners(
      [
        [c15, s15, 0],
        [-s15, c15, 0],
        [0, 0, 1],
      ],
      points,
    ),
  );
});

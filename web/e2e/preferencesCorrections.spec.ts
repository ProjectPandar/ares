import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));
const FOV = 35;

type Camera = {
  position: [number, number, number];
  target: [number, number, number];
  up: [number, number, number];
  viewUp: [number, number, number];
  zoom: number;
  distance: number;
};

const viewport = (page: Page) => shownTab(page).getByTestId("viewport");
const canvas = (page: Page) => viewport(page).locator("canvas");

async function ready(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
}

async function settled(page: Page) {
  await expect(viewport(page)).not.toHaveAttribute("data-drawing");
}

async function camera(page: Page): Promise<Camera> {
  await settled(page);
  return JSON.parse((await viewport(page).getAttribute("data-camera"))!) as Camera;
}

async function resetView(page: Page) {
  await page.keyboard.press("ControlOrMeta+0");
  await settled(page);
}

async function loadSingle(page: Page) {
  await ready(page);
  await page.getByTestId("import-input").setInputFiles(fixture("planar-cut/clone-single.3mf"));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(canvas(page)).toBeVisible();
  await resetView(page);
}

async function setZoomToMouse(page: Page) {
  await page.keyboard.press("Control+p");
  const dialog = page.getByRole("dialog", { name: "Preferences", exact: true });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("tab", { name: "Control", exact: true }).click();
  await dialog.getByRole("checkbox", { name: "Zoom to mouse position" }).check();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
}

const sub = (a: readonly number[], b: readonly number[]) => a.map((v, i) => v - b[i]);
const dot = (a: readonly number[], b: readonly number[]) => a.reduce((sum, v, i) => sum + v * b[i], 0);
const cross = (a: readonly number[], b: readonly number[]) => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
const normalize = (a: readonly number[]) => {
  const length = Math.hypot(...a);
  return a.map((value) => value / length);
};

/** Projects world point `point` with the probe's camera and the canvas rectangle (fov 35, Three camera). */
async function project(page: Page, cam: Camera, point: readonly number[]) {
  const box = (await canvas(page).boundingBox())!;
  const forward = normalize(sub(cam.target, cam.position));
  const right = normalize(cross(forward, cam.viewUp));
  const up = cross(right, forward);
  const view = sub(point, cam.position);
  const depth = dot(view, forward);
  const tanY = Math.tan((FOV * Math.PI) / 360);
  const tanX = tanY * (box.width / box.height);
  const ndcX = (dot(view, right) * cam.zoom) / (depth * tanX);
  const ndcY = (dot(view, up) * cam.zoom) / (depth * tanY);
  return {
    x: box.x + ((ndcX + 1) / 2) * box.width,
    y: box.y + ((1 - ndcY) / 2) * box.height,
  };
}

async function wheelAtCenter(page: Page, distance: number, mode = 0, notches = 1) {
  const box = (await canvas(page).boundingBox())!;
  await canvas(page).evaluate(
    (element, { x, y, deltaY, deltaMode, count }) => {
      for (let index = 0; index < count; index += 1)
        element.dispatchEvent(
          new WheelEvent("wheel", {
            deltaY,
            deltaMode,
            clientX: x,
            clientY: y,
            bubbles: true,
            cancelable: true,
          }),
        );
    },
    { x: box.x + box.width / 2, y: box.y + box.height / 2, deltaY: distance, deltaMode: mode, count: notches },
  );
  await settled(page);
}

test("zoom to mouse uses the scene near plane and keeps the surface point under the pointer", async ({ page }) => {
  test.setTimeout(180_000);
  await loadSingle(page);
  await setZoomToMouse(page);
  await resetView(page);
  const surface: [number, number, number] = [102, 43, 11];
  const before = await project(page, await camera(page), surface);
  await page.mouse.move(before.x, before.y);
  for (let index = 0; index < 3; index += 1) await page.mouse.wheel(0, -100);
  await settled(page);
  const after = await project(page, await camera(page), surface);
  expect(Math.hypot(after.x - before.x, after.y - before.y)).toBeLessThanOrEqual(2);
});

test("orbit keeps the selected object centre and the Ctrl bed pivot on the same screen point", async ({ page }) => {
  test.setTimeout(180_000);
  await loadSingle(page);
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  await resetView(page);
  const box = (await canvas(page).boundingBox())!;
  const start = { x: box.x + box.width * 0.15, y: box.y + box.height * 0.25 };
  const pivot: [number, number, number] = [80, 50, 6];
  const before = await project(page, await camera(page), pivot);
  await page.mouse.move(start.x, start.y);
  await page.mouse.down();
  await page.mouse.move(start.x + 40, start.y + 15, { steps: 6 });
  await page.mouse.up();
  await settled(page);
  const after = await project(page, await camera(page), pivot);
  expect(Math.hypot(after.x - before.x, after.y - before.y)).toBeLessThanOrEqual(2);

  await resetView(page);
  const center = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  const cameraBefore = await camera(page);
  const forward = normalize(sub(cameraBefore.target, cameraBefore.position));
  const t = -cameraBefore.position[2] / forward[2];
  const bedPivot = cameraBefore.position.map((value, index) => value + forward[index] * t);
  const bedBefore = await project(page, cameraBefore, bedPivot);
  await page.mouse.move(start.x, start.y);
  await page.keyboard.down("Control");
  await page.mouse.down();
  await page.mouse.move(start.x + 40, start.y + 15, { steps: 6 });
  await page.mouse.up();
  await page.keyboard.up("Control");
  await settled(page);
  const bedAfter = await project(page, await camera(page), bedPivot);
  expect(Math.hypot(bedAfter.x - bedBefore.x, bedAfter.y - bedBefore.y)).toBeLessThanOrEqual(2);
  expect(Math.hypot(bedBefore.x - center.x, bedBefore.y - center.y)).toBeLessThanOrEqual(2);
});

test("pan keeps the grabbed surface point under the pointer", async ({ page }) => {
  test.setTimeout(180_000);
  await loadSingle(page);
  const surface: [number, number, number] = [80, 43, 6];
  const before = await project(page, await camera(page), surface);
  const dx = 60;
  const dy = 30;
  await page.mouse.move(before.x, before.y);
  await page.mouse.down({ button: "middle" });
  await page.mouse.move(before.x + dx, before.y + dy, { steps: 6 });
  await page.mouse.up({ button: "middle" });
  await settled(page);
  const after = await project(page, await camera(page), surface);
  expect(Math.hypot(after.x - (before.x + dx), after.y - (before.y + dy))).toBeLessThanOrEqual(2);
});

test("wheel zoom respects its distance limits and one notch in every delta mode", async ({ page }) => {
  test.setTimeout(180_000);
  await loadSingle(page);
  const initial = await camera(page);
  await wheelAtCenter(page, 100, 0, 120);
  const farthest = await camera(page);
  expect(farthest.distance).toBeGreaterThan(initial.distance);
  await wheelAtCenter(page, 100, 0, 40);
  expect((await camera(page)).distance).toBeCloseTo(farthest.distance, 5);
  await resetView(page);
  await wheelAtCenter(page, -100, 0, 200);
  const nearest = await camera(page);
  expect(nearest.distance).toBeGreaterThan(0);
  await wheelAtCenter(page, -100, 0, 40);
  expect((await camera(page)).distance).toBeCloseTo(nearest.distance, 5);

  for (const [deltaY, deltaMode] of [
    [-100, 0],
    [-3, 1],
    [-1, 2],
  ] as const) {
    await resetView(page);
    const before = await camera(page);
    await wheelAtCenter(page, deltaY, deltaMode, 1);
    const after = await camera(page);
    expect(after.distance / before.distance).toBeCloseTo(0.9, 1);
  }
});

test("camera probe is published only when viewer probes are enabled", async ({ page }) => {
  await page.goto("/?probes=0");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await expect(viewport(page)).not.toHaveAttribute("data-camera");
  await ready(page);
  await expect(viewport(page)).toHaveAttribute("data-camera");
});

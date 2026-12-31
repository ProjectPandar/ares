import { readFileSync } from "node:fs";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import { pixel, type Point } from "./pixels";
import { poll, viewport } from "./measureFixture";

const FIXTURE = new URL("../../tests/parity/by-object-filament-header/ordinary-by-layer-tower.3mf", import.meta.url);
const BYTES = new Uint8Array(readFileSync(FIXTURE));

const sub = (a: readonly number[], b: readonly number[]) => a.map((v, i) => v - b[i]);
const dot = (a: readonly number[], b: readonly number[]) => a.reduce((s, v, i) => s + v * b[i], 0);
const cross = (a: readonly number[], b: readonly number[]) => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
const norm = (a: readonly number[]) => {
  const l = Math.hypot(...a);
  return a.map((v) => v / l);
};
async function project(page: import("@playwright/test").Page, point: readonly number[]): Promise<Point> {
  const cam = JSON.parse((await viewport(page).getAttribute("data-camera"))!) as {
    position: number[];
    target: number[];
    viewUp: number[];
    zoom: number;
  };
  const box = (await viewport(page).locator("canvas").boundingBox())!;
  const forward = norm(sub(cam.target, cam.position));
  const right = norm(cross(forward, cam.viewUp));
  const up = cross(right, forward);
  const view = sub(point, cam.position);
  const depth = dot(view, forward);
  const tanY = Math.tan((35 * Math.PI) / 360);
  const tanX = tanY * (box.width / box.height);
  return [
    (((dot(view, right) * cam.zoom) / (depth * tanX) + 1) / 2) * box.width,
    ((1 - (dot(view, up) * cam.zoom) / (depth * tanY)) / 2) * box.height,
  ];
}

test("Prepare draws the prime tower box before a slice", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "ordinary-by-layer-tower.3mf", BYTES);
  await poll(async () => (await uiProbe(page)).objects.length).toBeGreaterThan(0);
  await page.keyboard.press("ControlOrMeta+1");
  await page.getByRole("button", { name: "Fit to plate" }).click();
  await poll(async () => viewport(page).getAttribute("data-drawing")).toBe(null);
  // PrimeTowerPreview for by-object-filament-header/ordinary-by-layer-tower.3mf: pos (15, 220), size (26.15685, 26.15685).
  const centre = await project(page, [15 + 28.1068 / 2, 150 + 28.1068 / 2, 5]);
  const beside = await project(page, [15 + 28.1068 + 5, 150 + 28.1068 / 2, 5]);
  const tower = await pixel(page, centre);
  const plate = await pixel(page, beside);
  expect(tower).not.toBe(plate);
});

import type { Page } from "@playwright/test";
import { viewport } from "./measureFixture";

const FOV = 35;
type Camera = {
  position: [number, number, number];
  target: [number, number, number];
  viewUp: [number, number, number];
  zoom: number;
};
const sub = (a: readonly number[], b: readonly number[]) => a.map((value, index) => value - b[index]);
const dot = (a: readonly number[], b: readonly number[]) => a.reduce((sum, value, index) => sum + value * b[index], 0);
const cross = (a: readonly number[], b: readonly number[]) => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
const normalize = (a: readonly number[]) => {
  const length = Math.hypot(...a);
  return a.map((value) => value / length);
};

/** Projects a world point into the viewport canvas (CSS pixels local to the container). */
export async function project(page: Page, point: readonly number[]) {
  const camera = JSON.parse((await viewport(page).getAttribute("data-camera"))!) as Camera;
  const box = (await viewport(page).locator("canvas").boundingBox())!;
  const forward = normalize(sub(camera.target, camera.position));
  const right = normalize(cross(forward, camera.viewUp));
  const up = cross(right, forward);
  const view = sub(point, camera.position);
  const depth = dot(view, forward);
  const tanY = Math.tan((FOV * Math.PI) / 360);
  const tanX = tanY * (box.width / box.height);
  const ndcX = (dot(view, right) * camera.zoom) / (depth * tanX);
  const ndcY = (dot(view, up) * camera.zoom) / (depth * tanY);
  return [((ndcX + 1) / 2) * box.width, ((1 - ndcY) / 2) * box.height] as [number, number];
}

import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { shownTab } from "./shownTab";

export const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));
export const viewport = (page: Page) => shownTab(page).getByTestId("viewport");
export const canvas = (page: Page) => viewport(page).locator("canvas");
export async function settled(page: Page) {
  await expect(viewport(page)).not.toHaveAttribute("data-drawing");
}
export async function load(page: Page, path: string | { name: string; buffer: Buffer }) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page
    .getByTestId("import-input")
    .setInputFiles(
      typeof path === "string" ? fixture(path) : { name: path.name, mimeType: "model/3mf", buffer: path.buffer },
    );
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await settled(page);
}

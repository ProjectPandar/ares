import type { Page } from "@playwright/test";
import { shownTab } from "./shownTab";

type Camera = {
  position: number[];
  target: number[];
  viewUp: number[];
  zoom: number;
  projection?: "perspective" | "orthographic";
  orthoHalfHeight?: number;
};
const FOV = 35;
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
export async function project(page: Page, point: readonly number[]): Promise<[number, number]> {
  const viewport = shownTab(page).getByTestId("viewport");
  const camera = JSON.parse((await viewport.getAttribute("data-camera"))!) as Camera;
  const box = (await viewport.locator("canvas").boundingBox())!;
  const forward = normalize(sub(camera.target, camera.position));
  const right = normalize(cross(forward, camera.viewUp));
  const up = cross(right, forward);
  const view = sub(point, camera.position);
  if (camera.projection === "orthographic") {
    const halfHeight = (camera.orthoHalfHeight ?? 0) / camera.zoom;
    const halfWidth = halfHeight * (box.width / box.height);
    const ndcX = dot(view, right) / halfWidth;
    const ndcY = dot(view, up) / halfHeight;
    return [((ndcX + 1) / 2) * box.width, ((1 - ndcY) / 2) * box.height];
  }
  const depth = dot(view, forward);
  const tanY = Math.tan((FOV * Math.PI) / 360);
  const tanX = tanY * (box.width / box.height);
  const ndcX = (dot(view, right) * camera.zoom) / (depth * tanX);
  const ndcY = (dot(view, up) * camera.zoom) / (depth * tanY);
  return [((ndcX + 1) / 2) * box.width, ((1 - ndcY) / 2) * box.height];
}

/** World position of a volume in a column-major instance matrix (its matrix translation). */
export function volumeWorldPoint(instance: readonly number[], volume: readonly number[]): [number, number, number] {
  const [x, y, z] = [volume[12], volume[13], volume[14]];
  return [
    instance[0] * x + instance[4] * y + instance[8] * z + instance[12],
    instance[1] * x + instance[5] * y + instance[9] * z + instance[13],
    instance[2] * x + instance[6] * y + instance[10] * z + instance[14],
  ];
}

/** Click a viewport-local point on the shown canvas. */
export async function clickCanvas(page: Page, point: readonly [number, number], button: "left" | "right" = "left") {
  const viewport = shownTab(page).getByTestId("viewport");
  await viewport.locator("canvas").waitFor();
  await page.waitForFunction(
    (element) => element.getAttribute("data-drawing") === null,
    await viewport.elementHandle(),
  );
  const box = (await viewport.locator("canvas").boundingBox())!;
  await page.mouse.click(box.x + point[0], box.y + point[1], { button });
}

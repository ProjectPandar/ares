import { expect, type Page } from "@playwright/test";
import { canvas, viewport } from "./groupTransformSupport";
import { shownTab } from "./shownTab";

export type Point = [number, number];

type Camera = {
  position: [number, number, number];
  target: [number, number, number];
  viewUp: [number, number, number];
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

async function cameraBasis(page: Page) {
  const camera = JSON.parse((await viewport(page).getAttribute("data-camera"))!) as Camera;
  const box = (await canvas(page).boundingBox())!;
  const forward = normalize(sub(camera.target, camera.position));
  const right = normalize(cross(forward, camera.viewUp));
  const up = cross(right, forward);
  const orthographic = camera.projection === "orthographic";
  const tanY = Math.tan((FOV * Math.PI) / 360);
  const tanX = tanY * (box.width / box.height);
  const halfHeight = orthographic ? (camera.orthoHalfHeight ?? 0) / camera.zoom : 0;
  return {
    camera,
    box,
    forward,
    right,
    up,
    tanX,
    tanY,
    orthographic,
    halfHeight,
  };
}

export async function project(page: Page, point: readonly number[]) {
  const { camera, box, forward, right, up, tanX, tanY, orthographic, halfHeight } = await cameraBasis(page);
  const view = sub(point, camera.position);
  if (orthographic) {
    const halfWidth = halfHeight * (box.width / box.height);
    const ndcX = dot(view, right) / halfWidth;
    const ndcY = dot(view, up) / halfHeight;
    return [((ndcX + 1) / 2) * box.width, ((1 - ndcY) / 2) * box.height] as Point;
  }
  const depth = dot(view, forward);
  const ndcX = (dot(view, right) * camera.zoom) / (depth * tanX);
  const ndcY = (dot(view, up) * camera.zoom) / (depth * tanY);
  return [((ndcX + 1) / 2) * box.width, ((1 - ndcY) / 2) * box.height] as Point;
}

async function screenRay(page: Page, point: Point) {
  const { camera, box, forward, right, up, tanX, tanY, orthographic, halfHeight } = await cameraBasis(page);
  const ndcX = (point[0] / box.width) * 2 - 1;
  const ndcY = 1 - (point[1] / box.height) * 2;
  if (orthographic) {
    const halfWidth = halfHeight * (box.width / box.height);
    const onTarget = camera.target.map(
      (value, index) => value + right[index] * ndcX * halfWidth + up[index] * ndcY * halfHeight,
    );
    const distance = Math.hypot(...sub(camera.position, camera.target));
    return {
      origin: onTarget.map((value, index) => value - forward[index] * distance),
      direction: forward,
      box,
    };
  }
  const direction = normalize([
    forward[0] + (right[0] * (ndcX * tanX)) / camera.zoom + (up[0] * (ndcY * tanY)) / camera.zoom,
    forward[1] + (right[1] * (ndcX * tanX)) / camera.zoom + (up[1] * (ndcY * tanY)) / camera.zoom,
    forward[2] + (right[2] * (ndcX * tanX)) / camera.zoom + (up[2] * (ndcY * tanY)) / camera.zoom,
  ]);
  return { origin: camera.position, direction, box };
}

function rayCone(
  origin: number[],
  direction: number[],
  base: number[],
  axis: number[],
  length: number,
  radius: number,
) {
  const offset = sub(origin, base);
  const oy = dot(offset, axis);
  const dy = dot(direction, axis);
  const oPerp = offset.map((value, index) => value - axis[index] * oy);
  const dPerp = direction.map((value, index) => value - axis[index] * dy);
  const a = dot(dPerp, dPerp) - (radius * radius * dy * dy) / (length * length);
  const k = 1 - oy / length;
  const b = 2 * (dot(oPerp, dPerp) + (radius * radius * k * dy) / length);
  const c = dot(oPerp, oPerp) - radius * radius * k * k;
  const discriminant = b * b - 4 * a * c;
  if (discriminant < 0) return origin.slice();
  const sqrt = Math.sqrt(discriminant);
  const candidates = [(-b - sqrt) / (2 * a), (-b + sqrt) / (2 * a)]
    .filter((t) => t > 0)
    .sort((left, right) => left - right);
  const t = candidates[0] ?? 0;
  return origin.map((value, index) => value + direction[index] * t);
}

/** Pointer path for one exact Move arrow drag of `delta` along `axis` (world). */
export async function moveArrow(
  page: Page,
  handle: "x" | "y" | "z",
  axis: [number, number, number],
  delta: number,
  center: [number, number, number],
  size: [number, number, number],
) {
  const shown = JSON.parse((await viewport(page).getAttribute("data-gizmo"))!) as Record<string, Point>;
  const camera = JSON.parse((await viewport(page).getAttribute("data-camera"))!) as Camera;
  const from = shown[handle];
  const ray = await screenRay(page, from);
  const height = (await canvas(page).boundingBox())!.height;
  const orthographic = camera.projection === "orthographic";
  const pixel = orthographic
    ? (2 * ((camera.orthoHalfHeight ?? 0) / camera.zoom)) / height
    : (2 * Math.hypot(...sub(ray.origin, center)) * Math.tan((FOV * Math.PI) / 360)) / camera.zoom / height;
  const axisIndex = axis.findIndex((value) => value !== 0);
  const length = size[axisIndex] / 2 + 20 * pixel;
  const base = center.map((value, index) => value + axis[index] * length);
  const hit = rayCone(ray.origin, ray.direction, base, axis, 12 * pixel, 5 * pixel);
  const target = hit.map((value, index) => value + axis[index] * delta);
  return [from, await project(page, target)] as [Point, Point];
}

/** Selects an axis view (`Camera::select_view`) and waits for the camera to turn. */
export async function setView(page: Page, name: "Top" | "Bottom" | "Front" | "Right" | "Iso") {
  if (name === "Iso") await shownTab(page).locator(".view-cube-corner").click();
  else
    await page.keyboard.press(
      {
        Top: "Control+1",
        Bottom: "Control+2",
        Front: "Control+3",
        Right: "Control+6",
      }[name],
    );
  const want =
    name === "Iso"
      ? normalize([-0.5, -0.5, Math.SQRT1_2])
      : name === "Top"
        ? normalize([0, -1e-4, 1])
        : name === "Bottom"
          ? normalize([0, -1e-4, -1])
          : name === "Front"
            ? [0, -1, 0]
            : [1, 0, 0];
  await expect
    .poll(async () => {
      const camera = JSON.parse((await viewport(page).getAttribute("data-camera"))!) as Camera;
      return dot(normalize(sub(camera.position, camera.target)), want);
    })
    .toBeGreaterThan(0.9999);
}

/** Pointer path for one exact Rotate ring drag from angle 0 to `degrees` about `axis`. */
export async function rotateRing(page: Page, axis: "x" | "y" | "z", degrees: number) {
  const shown = JSON.parse((await viewport(page).getAttribute("data-gizmo"))!) as {
    ring: { center: [number, number, number]; radius: number };
  };
  const { center, radius } = shown.ring;
  const point = (angle: number) => {
    const [cos, sin] = [Math.cos((angle * Math.PI) / 180), Math.sin((angle * Math.PI) / 180)];
    if (axis === "z") return [center[0] + radius * cos, center[1] + radius * sin, center[2]];
    if (axis === "x") return [center[0], center[1] + radius * cos, center[2] + radius * sin];
    return [center[0] + radius * cos, center[1], center[2] - radius * sin];
  };
  const start = 45;
  return [(await project(page, point(start))) as Point, (await project(page, point(start + degrees))) as Point] as [
    Point,
    Point,
  ];
}

/** Pointer path for the uniform corner handle to scale the common box to `factor` about its centre. */
export async function scaleCorner(
  page: Page,
  factor: number,
  center: [number, number, number],
  size: [number, number, number],
) {
  const shown = JSON.parse((await viewport(page).getAttribute("data-gizmo"))!) as Record<string, Point>;
  const bottom: [number, number, number] = [center[0], center[1], center[2] - size[2] / 2];
  const corner: [number, number, number] = [bottom[0] + size[0] / 2, bottom[1] + size[1] / 2, bottom[2]];
  const target: [number, number, number] = bottom.map(
    (value, index) => value + factor * (corner[index] - value),
  ) as never;
  return [shown.uniform, await project(page, target)] as [Point, Point];
}

export async function drag(page: Page, [from, to]: [Point, Point], steps = 8) {
  const box = (await canvas(page).boundingBox())!;
  await page.mouse.move(box.x + from[0], box.y + from[1]);
  await page.mouse.down();
  await page.mouse.move(box.x + to[0], box.y + to[1], { steps });
}

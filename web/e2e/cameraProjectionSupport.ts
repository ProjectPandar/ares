import { expect, type Page } from "@playwright/test";
import { project } from "./cameraProjection";
import { viewport } from "./groupTransformSupport";
import { fixture as sectionFixture, poll, viewport as fixtureViewport } from "./measureFixture";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";

export type Mode = "perspective" | "orthographic";
export type CameraProbe = {
  position: [number, number, number];
  target: [number, number, number];
  viewUp: [number, number, number];
  zoom: number;
  projection: Mode;
  orthoHalfHeight: number;
};

export const camera = async (page: Page) =>
  JSON.parse((await viewport(page).getAttribute("data-camera"))!) as CameraProbe;

export const openView = async (page: Page) => {
  const button = page.getByRole("button", { name: "Menu", exact: true });
  await expect(button).toBeVisible({ timeout: 5_000 });
  await button.click();
  const menu = page.getByRole("menu", { name: "Menu", exact: true });
  const view = menu.getByRole("menuitem", { name: "View", exact: true });
  await expect(view).toBeVisible({ timeout: 5_000 });
  await view.click();
  const submenu = page.getByRole("menu", { name: "View", exact: true });
  await expect(submenu).toBeVisible();
  return submenu;
};

export const openCanvasView = async (page: Page) => {
  const button = page.getByRole("toolbar", { name: "Canvas toolbar" }).getByRole("button", { name: "View menu" });
  await expect(button).toBeVisible({ timeout: 5_000 });
  await button.click();
  return page.getByRole("menu", { name: "View menu" });
};

export async function setProjection(page: Page, mode: Mode) {
  const menu = await openView(page);
  const label = mode === "perspective" ? "Use Perspective View" : "Use Orthogonal View";
  await menu.getByRole("menuitemradio", { name: label, exact: true }).click();
  await expect(viewport(page)).toHaveAttribute("data-camera", new RegExp(`"projection":"${mode}"`));
}

export const sub = (a: readonly number[], b: readonly number[]) => a.map((value, index) => value - b[index]);
export const dot = (a: readonly number[], b: readonly number[]) =>
  a.reduce((sum, value, index) => sum + value * b[index], 0);
export const cross = (a: readonly number[], b: readonly number[]) => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
export const normalize = (a: readonly number[]) => {
  const length = Math.hypot(...a);
  return a.map((value) => value / length);
};

export async function targetPlaneSize(page: Page) {
  const probe = await camera(page);
  const box = (await fixtureViewport(page).locator("canvas").boundingBox())!;
  const forward = normalize(sub(probe.target, probe.position));
  const right = normalize(cross(forward, probe.viewUp));
  const up = cross(right, forward);
  const target = probe.target;
  const point = (axis: readonly number[], sign: number) =>
    target.map((value, index) => value + axis[index] * sign * 10) as [number, number, number];
  const [left, rightPoint] = await Promise.all([project(page, point(right, -1)), project(page, point(right, 1))]);
  const [bottom, top] = await Promise.all([project(page, point(up, -1)), project(page, point(up, 1))]);
  expect(box.width).toBeGreaterThan(0);
  return [
    Math.hypot(left[0] - rightPoint[0], left[1] - rightPoint[1]),
    Math.hypot(top[0] - bottom[0], top[1] - bottom[1]),
  ];
}

export async function openFixture(page: Page) {
  await openApp(page);
  await importAppFixture(page, "section-pixels.3mf", new Uint8Array(sectionFixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await page.getByTestId("view-toolbar").getByRole("button", { name: "Fit to objects" }).click();
  await poll(async () => await viewport(page).getAttribute("data-drawing")).toBe(null);
}

export async function plateView(page: Page) {
  await page.keyboard.press("Control+7");
  await page.getByTestId("view-toolbar").getByRole("button", { name: "Fit to plate" }).click();
  await poll(async () => await viewport(page).getAttribute("data-drawing")).toBe(null);
  await expect
    .poll(async () => {
      const probe = await camera(page);
      return dot(normalize(sub(probe.position, probe.target)), normalize([0, -Math.SQRT1_2, Math.SQRT1_2]));
    })
    .toBeGreaterThan(0.9999);
}

export async function bedCorners(page: Page) {
  const shape = JSON.parse((await viewport(page).getAttribute("data-bed"))!) as { polygon: [number, number][] };
  const plates = JSON.parse((await viewport(page).getAttribute("data-plates"))!) as {
    origins: [number, number][];
    current: number;
  };
  const [ox, oy] = plates.origins[plates.current];
  const xs = shape.polygon.map(([x]) => x + ox);
  const ys = shape.polygon.map(([, y]) => y + oy);
  const [minX, maxX, minY, maxY] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  return [
    [minX, minY, 0],
    [maxX, minY, 0],
    [maxX, maxY, 0],
    [minX, maxY, 0],
  ] as const;
}

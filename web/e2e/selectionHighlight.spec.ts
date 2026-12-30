import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));
const viewport = (page: Page) => shownTab(page).getByTestId("viewport");
const canvas = (page: Page) => viewport(page).locator("canvas");
const rows = (page: Page) => page.getByTestId("object-list").locator(".object-row:not(.plate-row)");
const FOV = 35;
type Camera = {
  position: [number, number, number];
  target: [number, number, number];
  viewUp: [number, number, number];
  zoom: number;
};

async function load(page: Page, path: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(fixture(path));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(viewport(page)).not.toHaveAttribute("data-drawing");
}

async function settled(page: Page) {
  await expect(viewport(page)).not.toHaveAttribute("data-drawing");
}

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
async function project(page: Page, point: readonly number[]) {
  const camera = JSON.parse((await viewport(page).getAttribute("data-camera"))!) as Camera;
  const box = (await canvas(page).boundingBox())!;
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

/** The drawn canvas RGB at a viewport-local point. */
async function pixel(page: Page, point: [number, number]) {
  await settled(page);
  return viewport(page).evaluate(async (container, [x, y]) => {
    const image = new Image();
    image.src = container.querySelector("canvas")!.toDataURL("image/png");
    await image.decode();
    const window = new OffscreenCanvas(image.width, image.height);
    const context = window.getContext("2d")!;
    context.drawImage(image, 0, 0);
    const scale = image.width / container.clientWidth;
    return [...context.getImageData(Math.round(x * scale), Math.round(y * scale), 1, 1).data.slice(0, 3)].join(",");
  }, point);
}

async function moveCenter(page: Page, row: number | null, part?: string): Promise<[number, number]> {
  if (part === undefined) await rows(page).nth(row!).click();
  else {
    const object = rows(page).nth(row!);
    if ((await object.getAttribute("aria-expanded")) !== "true")
      await object.getByRole("button", { name: "Toggle parts" }).click();
    await page.getByTestId("object-list").locator(".object-row.object-part").filter({ hasText: part }).first().click();
  }
  const move = page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Move", exact: true });
  await move.click();
  await expect(viewport(page)).toHaveAttribute("data-gizmo", /"mode":"move"/);
  const center = (JSON.parse((await viewport(page).getAttribute("data-gizmo"))!) as { center: [number, number] })
    .center;
  await move.click();
  await expect(viewport(page)).not.toHaveAttribute("data-gizmo");
  return center;
}

test("Select All highlights every selected object in the canvas", async ({ page }) => {
  test.setTimeout(120_000);
  await load(page, "planar-cut/align-front-two-objects.3mf");
  const first = await moveCenter(page, 0);
  const second = await moveCenter(page, 1);
  await page.keyboard.press("Escape");
  await expect(rows(page).first()).toHaveAttribute("aria-selected", "false");
  const baseFirst = await pixel(page, first);
  const baseSecond = await pixel(page, second);
  await page.keyboard.press("ControlOrMeta+a");
  await expect(rows(page).nth(0)).toHaveAttribute("aria-selected", "true");
  await expect(rows(page).nth(1)).toHaveAttribute("aria-selected", "true");
  await expect.poll(() => pixel(page, first)).not.toBe(baseFirst);
  await expect.poll(() => pixel(page, second)).not.toBe(baseSecond);
});

test("Ctrl+click in the object list highlights all selected rows in the canvas", async ({ page }) => {
  test.setTimeout(120_000);
  await load(page, "planar-cut/align-front-two-objects.3mf");
  const first = await moveCenter(page, 0);
  const second = await moveCenter(page, 1);
  await page.keyboard.press("Escape");
  const baseFirst = await pixel(page, first);
  const baseSecond = await pixel(page, second);
  await rows(page).nth(0).click();
  await expect(rows(page).nth(0)).toHaveAttribute("aria-selected", "true");
  await expect.poll(() => pixel(page, first)).not.toBe(baseFirst);
  expect(await pixel(page, second)).toBe(baseSecond);
  await rows(page)
    .nth(1)
    .click({ modifiers: ["Control"] });
  await expect(rows(page).nth(0)).toHaveAttribute("aria-selected", "true");
  await expect(rows(page).nth(1)).toHaveAttribute("aria-selected", "true");
  await expect.poll(() => pixel(page, first)).not.toBe(baseFirst);
  await expect.poll(() => pixel(page, second)).not.toBe(baseSecond);
});

test("selecting one part highlights only that part, not the other part of the object", async ({ page }) => {
  test.setTimeout(120_000);
  await load(page, "by-object-filament-header/mixed-parts-by-object-tower.3mf");
  const probe = JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!) as {
    probe: {
      objects: { name: string; instances: { matrix: number[] }[]; volumes: { name: string; matrix: number[] }[] }[];
    };
  };
  const object = probe.probe.objects.find(({ name }) => name === "Object 1")!;
  const world = (volumeName: string) => {
    const volume = object.volumes.find(({ name }) => name === volumeName)!;
    const instance = object.instances[0].matrix;
    const matrix = volume.matrix;
    const x = matrix[12] ?? 0;
    const y = matrix[13] ?? 0;
    const z = matrix[14] ?? 0;
    return [
      instance[0] * x + instance[4] * y + instance[8] * z + instance[12],
      instance[1] * x + instance[5] * y + instance[9] * z + instance[13],
      instance[2] * x + instance[6] * y + instance[10] * z + instance[14],
    ];
  };
  const first = await project(page, world("Part 1"));
  const second = await project(page, world("Part 2"));
  const baseFirst = await pixel(page, first);
  const baseSecond = await pixel(page, second);
  const objectRow = rows(page).filter({ hasText: "Object 1" }).first();
  await objectRow.getByRole("button", { name: "Toggle parts" }).click();
  const part = page.getByTestId("object-list").locator(".object-row.object-part").filter({ hasText: "Part 1" }).first();
  await part.click();
  await expect(part).toHaveAttribute("aria-selected", "true");
  await expect.poll(() => pixel(page, first)).not.toBe(baseFirst);
  expect(await pixel(page, second)).toBe(baseSecond);
});

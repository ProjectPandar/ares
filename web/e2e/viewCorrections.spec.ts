import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { project, setView } from "./groupTransformPointer";
import { canvas } from "./groupTransformSupport";
import { importAppFixture, openApp } from "./platerOpsOracle";

const root = fileURLToPath(new URL("../../", import.meta.url));
const fixture = (name: string) => readFileSync(`${root}tests/parity/plater-shading/${name}`);
type Rgb = [number, number, number];

async function openWithConfig(page: Page, patch: Record<string, unknown> = {}) {
  const config = { ...FIRST_RUN_CONFIG, ...patch };
  await page.addInitScript((configJson) => {
    localStorage.setItem("ares.config", configJson);
  }, JSON.stringify(config));
  await openApp(page);
}

async function pixel(page: Page, world: readonly [number, number, number]): Promise<Rgb> {
  const at = await project(page, world);
  return canvas(page).evaluate((node, point) => {
    const source = node as HTMLCanvasElement;
    const rect = source.getBoundingClientRect();
    const copy = document.createElement("canvas");
    copy.width = source.width;
    copy.height = source.height;
    const context = copy.getContext("2d")!;
    context.drawImage(source, 0, 0);
    const x = Math.round((point[0] / rect.width) * source.width);
    const y = Math.round((point[1] / rect.height) * source.height);
    const data = context.getImageData(x, y, 1, 1).data;
    return [data[0], data[1], data[2]] as [number, number, number];
  }, at);
}

async function countExact(page: Page, rgb: Rgb): Promise<number> {
  return canvas(page).evaluate((node, want) => {
    const source = node as HTMLCanvasElement;
    const copy = document.createElement("canvas");
    copy.width = source.width;
    copy.height = source.height;
    const context = copy.getContext("2d")!;
    context.drawImage(source, 0, 0);
    const data = context.getImageData(0, 0, source.width, source.height).data;
    let count = 0;
    for (let i = 0; i < data.length; i += 4)
      if (data[i] === want[0] && data[i + 1] === want[1] && data[i + 2] === want[2]) count++;
    return count;
  }, rgb);
}

async function whiteNear(page: Page, at: readonly [number, number], radius = 4): Promise<number> {
  return canvas(page).evaluate(
    (node, { point, reach }) => {
      const source = node as HTMLCanvasElement;
      const rect = source.getBoundingClientRect();
      const copy = document.createElement("canvas");
      copy.width = source.width;
      copy.height = source.height;
      const context = copy.getContext("2d")!;
      context.drawImage(source, 0, 0);
      const sx = source.width / rect.width;
      const sy = source.height / rect.height;
      const x = Math.round(point[0] * sx);
      const y = Math.round(point[1] * sy);
      const data = context.getImageData(x - reach, y - reach, reach * 2 + 1, reach * 2 + 1).data;
      let count = 0;
      for (let i = 0; i < data.length; i += 4) if (data[i] > 240 && data[i + 1] > 240 && data[i + 2] > 240) count++;
      return count;
    },
    { point: at, reach: radius },
  );
}

test("Outline is off by default in the plate view", async ({ page }) => {
  test.setTimeout(120_000);
  await openWithConfig(page);
  await importAppFixture(page, "step-part.3mf", fixture("step-part.3mf"));
  await page.keyboard.press("ControlOrMeta+a");
  await expect.poll(() => countExact(page, [252, 252, 252])).toBeLessThan(20);
});

test("Outline draws 252 pixels only when enabled, in plate view and not in top view", async ({ page }) => {
  test.setTimeout(120_000);
  await openWithConfig(page, { showOutline: true });
  await importAppFixture(page, "step-part.3mf", fixture("step-part.3mf"));
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).waitFor({ state: "visible" });
  await page.keyboard.press("ControlOrMeta+a");
  await expect.poll(async () => pixel(page, [110, 110, 10])).toEqual([206, 172, 162]);
  await expect.poll(() => countExact(page, [252, 252, 252])).toBeGreaterThan(80);
  await setView(page, "Top");
  await expect.poll(() => countExact(page, [252, 252, 252])).toBeLessThan(20);
});

test("a selected cube shows the selection box at its corners and not at the middle of its edges", async ({ page }) => {
  test.setTimeout(120_000);
  await openWithConfig(page);
  await importAppFixture(page, "one-cube.3mf", fixture("one-cube.3mf"));
  await page.keyboard.press("ControlOrMeta+a");
  await setView(page, "Top");
  await expect.poll(async () => pixel(page, [110, 110, 9.9])).toEqual([199, 166, 156]);
  for (const [x, y] of [
    [105, 105],
    [115, 105],
    [115, 115],
    [105, 115],
  ]) {
    await expect.poll(async () => whiteNear(page, await project(page, [x, y, 9.9]))).toBeGreaterThan(0);
  }
  for (const point of [
    [110, 105, 9.9],
    [115, 110, 9.9],
    [110, 115, 9.9],
    [105, 110, 9.9],
  ] as const) {
    await expect.poll(async () => whiteNear(page, await project(page, point))).toBe(0);
  }
});

test("a round delta bed darkens the part fragments outside it", async ({ page }) => {
  test.setTimeout(120_000);
  await openWithConfig(page);
  await importAppFixture(page, "delta-edge.3mf", fixture("delta-edge.3mf"));
  await setView(page, "Top");
  const inside = await pixel(page, [146, 0, 10]);
  const outside = await pixel(page, [152, 0, 10]);
  expect(Math.max(...inside.map((value, axis) => Math.abs(value - [192, 93, 62][axis])))).toBeLessThanOrEqual(2);
  expect(Math.max(...outside.map((value, axis) => Math.abs(value - [128, 62, 41][axis])))).toBeLessThanOrEqual(2);
});

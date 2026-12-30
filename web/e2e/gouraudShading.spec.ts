import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { project, setView } from "./groupTransformPointer";
import { canvas } from "./groupTransformSupport";
import { importAppFixture, openApp } from "./platerOpsOracle";

const root = fileURLToPath(new URL("../../", import.meta.url));
const fixture = (name: string) => readFileSync(`${root}tests/parity/plater-shading/${name}`);

type Rgb = [number, number, number];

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

async function expectPixel(page: Page, world: readonly [number, number, number], expected: Rgb, label: string) {
  await expect
    .poll(async () => {
      const got = await pixel(page, world);
      return Math.max(...got.map((value, index) => Math.abs(value - expected[index])));
    }, `${label}: expected ${expected}`)
    .toBeLessThanOrEqual(2);
}

async function expectBlend(
  page: Page,
  world: readonly [number, number, number],
  backdrop: Rgb,
  source: [number, number, number],
  alpha: number,
  label: string,
) {
  const expected: [number, number, number] = [0, 1, 2].map((axis) =>
    Math.round(alpha * source[axis] * 255 + (1 - alpha) * backdrop[axis]),
  ) as never;
  await expect
    .poll(async () => {
      const got = await pixel(page, world);
      return Math.max(...got.map((value, index) => Math.abs(value - expected[index])));
    }, `${label}: expected ${expected} from backdrop ${backdrop}`)
    .toBeLessThanOrEqual(2);
}

test("the Prepare volumes follow the 140 gouraud light in eye space", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "one-cube.3mf", fixture("one-cube.3mf"));
  // One-cube sits at z 4.9 (bottom -0.1) so the bottom face is not hidden by the bed plane (bed is W29's).
  const top = [110, 110, 9.9] as const;
  const front = [110, 105, 4.9] as const;
  const bottom = [110, 110, -0.1] as const;

  // Default plate view: top face (199,96,64), front face (115,56,37).
  await expectPixel(page, top, [199, 96, 64], "plate top unselected");
  await expectPixel(page, front, [115, 56, 37], "plate front unselected");
  await page.keyboard.press("ControlOrMeta+a");
  await expect.poll(() => page.getByText("Object operations", { exact: true }).isVisible()).toBe(true);
  await expectPixel(page, top, [206, 172, 162], "plate top selected");
  await expectPixel(page, front, [119, 99, 93], "plate front selected");
  await page.keyboard.press("Escape");
  await setView(page, "Top");
  await expectPixel(page, top, [192, 93, 62], "top unselected");
  await page.keyboard.press("ControlOrMeta+a");
  await expectPixel(page, top, [199, 166, 156], "top selected");
  await page.keyboard.press("Escape");
  await setView(page, "Front");
  await expectPixel(page, front, [192, 93, 62], "front unselected");
  await page.keyboard.press("ControlOrMeta+a");
  await expectPixel(page, front, [199, 166, 156], "front selected");
  await page.keyboard.press("Escape");
  await setView(page, "Bottom");
  await expectPixel(page, bottom, [192, 93, 62], "bottom unselected");
  await page.keyboard.press("ControlOrMeta+a");
  await expectPixel(page, bottom, [199, 166, 156], "bottom selected");
});

test("a black filament is lifted to 0.2 before the gouraud light", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "black-cube.3mf", fixture("black-cube.3mf"));
  const top = [110, 110, 10] as const;
  const front = [110, 105, 5] as const;
  // adjust_color_for_rendering: (0,0,0,1) -> (0.2,0.2,0.2,1); selected HSL lightness +0.25 -> 0.45.
  await expectPixel(page, top, [42, 42, 42], "black plate top unselected");
  await expectPixel(page, front, [24, 24, 24], "black plate front unselected");
  await page.keyboard.press("ControlOrMeta+a");
  await expect.poll(() => page.getByText("Object operations", { exact: true }).isVisible()).toBe(true);
  await expectPixel(page, top, [94, 94, 94], "black plate top selected");
  await expectPixel(page, front, [54, 54, 54], "black plate front selected");
  await page.keyboard.press("Escape");
  await setView(page, "Top");
  await expectPixel(page, top, [40, 40, 40], "black top unselected");
  await page.keyboard.press("ControlOrMeta+a");
  await expectPixel(page, top, [91, 91, 91], "black top selected");
});

test("a modifier draws with its transparent colour over the background", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "modifier-cube.3mf", fixture("modifier-cube.3mf"));
  await setView(page, "Front");
  const face = [110, 105, 5] as const;
  const beside = [80, 105, 5] as const;
  const backdrop = await pixel(page, beside);
  // ParameterModifier: (1,1,0,0.6) from 3DScene.cpp:201; front face eye normal +Z, intensity .7917279 + specular .000333.
  const intensity = 0.3 + 0.48 * 0.7624929 + 0.18 * 0.6985074 + 0.075 * 0.7624929 ** 20;
  await expectBlend(page, face, backdrop, [intensity, intensity, 0.075 * 0.7624929 ** 20], 0.6, "modifier");
});

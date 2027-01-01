import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { project, setView } from "./groupTransformPointer";
import { canvas, viewport } from "./groupTransformSupport";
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
  const bottom = [107, 107, -0.1] as const;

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

test("a selected part has the 3 px silhouette in its lit fill colour", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "one-cube.3mf", fixture("one-cube.3mf"));
  await setView(page, "Top");
  await page.keyboard.press("ControlOrMeta+a");
  await expect.poll(() => page.getByText("Object operations", { exact: true }).isVisible()).toBe(true);
  const top = [110, 110, 9.9] as const;
  await expectPixel(page, top, [199, 166, 156], "selected face");
  const [cx, cy] = await project(page, top);
  const corner = await canvas(page).evaluate(
    (node, point) => {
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
      const data = context.getImageData(x - 16, y - 16, 32, 32).data;
      let whites = 0;
      for (let i = 0; i < data.length; i += 4)
        if (data[i] === 255 && data[i + 1] === 255 && data[i + 2] === 255) whites++;
      return { whites, sample: [data[(16 * 32 + 16) * 4], data[(16 * 32 + 16) * 4 + 1], data[(16 * 32 + 16) * 4 + 2]] };
    },
    [cx, cy],
  );
  expect(Math.max(...corner.sample.map((value, axis) => Math.abs(value - [199, 166, 156][axis])))).toBeLessThanOrEqual(
    2,
  );
  expect(corner.whites, "white silhouette pixels around the selected face").toBeGreaterThan(30);
});

test("fragments of a part outside the bed are darkened", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "outside-cube.3mf", fixture("outside-cube.3mf"));
  await setView(page, "Top");
  // Cube x 212..222 on a 0..220 bed: inside face normal, outside fragments rgb * 2/3.
  await expectPixel(page, [214, 110, 10], [192, 93, 62], "inside bed");
  await expectPixel(page, [221, 110, 10], [128, 62, 41], "outside bed");
});

test("the overhang highlight is in the gouraud shader", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "overhang-cube.3mf", fixture("overhang-cube.3mf"));
  await setView(page, "Bottom");
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  await page
    .getByRole("toolbar", { name: "Gizmos" })
    .getByRole("button", { name: "Support Painting", exact: true })
    .click();
  const panel = page.getByRole("region", { name: "Support Painting", exact: true });
  await expect(panel).toBeVisible();
  await panel.getByLabel(/Highlight overhangs/).evaluate((element) => {
    const field = element as HTMLInputElement;
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(field, "30");
    field.dispatchEvent(new Event("input", { bubbles: true }));
    field.dispatchEvent(new Event("change", { bubbles: true }));
  });
  const face = [107, 107, -0.3] as const;
  // Selected brightened base (0.983,0.822,0.772); normal_z=-1 < -cos(30): base*0.5 + LightRed(0.78,0,0)*0.5;
  // bottom eye normal +Z -> intensity .7917279; the opaque pass ignores alpha 0.8.
  await expectPixel(page, face, [178, 83, 78], "overhang");
});

async function countNear(page: Page, point: readonly [number, number], rgb: Rgb): Promise<number> {
  return canvas(page).evaluate(
    (node, { at, want }) => {
      const source = node as HTMLCanvasElement;
      const rect = source.getBoundingClientRect();
      const copy = document.createElement("canvas");
      copy.width = source.width;
      copy.height = source.height;
      const context = copy.getContext("2d")!;
      context.drawImage(source, 0, 0);
      const sx = source.width / rect.width;
      const sy = source.height / rect.height;
      const x = Math.round(at[0] * sx) - 24;
      const y = Math.round(at[1] * sy) - 24;
      const data = context.getImageData(x, y, 49, 49).data;
      let count = 0;
      for (let i = 0; i < data.length; i += 4)
        if (
          Math.max(Math.abs(data[i] - want[0]), Math.abs(data[i + 1] - want[1]), Math.abs(data[i + 2] - want[2])) <= 2
        )
          count++;
      return count;
    },
    { at: point, want: rgb },
  );
}

test("gizmo grabbers use the 140 gouraud_light light", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "one-cube.3mf", fixture("one-cube.3mf"));
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Scale", exact: true }).click();
  await expect
    .poll(async () => JSON.parse((await viewport(page).getAttribute("data-gizmo")) ?? "{}").mode)
    .toBe("scale");
  const handles = JSON.parse((await viewport(page).getAttribute("data-gizmo"))!) as Record<string, [number, number]>;
  // Official 2.5.5 plate-view scale cube top faces: gouraud_light with emission 0.1 gives colour * 0.9208.
  const expected: Record<string, Rgb> = {
    x: [235, 55, 84],
    y: [92, 184, 22],
    z: [43, 125, 215],
    uniform: [0, 235, 235],
  };
  for (const [name, rgb] of Object.entries(expected)) {
    await expect.poll(async () => countNear(page, handles[name], rgb), `${name} ${rgb}`).toBeGreaterThan(5);
  }
});

test("the taller extruder only band between the two printable heights is darkened", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "two-heights.3mf", fixture("two-heights.3mf"));
  // The cube top sits at z 9.9, inside the 5..10 mm band; 199,96,64 darkened by 0.7 towards black.
  await expectPixel(page, [110, 110, 9.9], [60, 29, 19], "top face in the taller-extruder height band");
});

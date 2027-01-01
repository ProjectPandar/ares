import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { drag, moveArrow, project, setView } from "./groupTransformPointer";
import { canvas, openGizmo, viewport } from "./groupTransformSupport";
import { importAppFixture, openApp } from "./platerOpsOracle";
import { shownTab } from "./shownTab";

const fixture = (name: string) =>
  readFileSync(fileURLToPath(new URL(`../../tests/parity/plater-shading/${name}`, import.meta.url)));
type Rgb = [number, number, number];
type ShadowProbe = {
  mode: string;
  passes: number;
  valid: boolean;
  texture: boolean;
  casters: number;
  light?: [number, number, number];
};
type GlStats = { draws: number; created: number; textures: [number, number, number][] };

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
    return [data[0], data[1], data[2]] as Rgb;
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

async function toggleRealistic(page: Page) {
  const toolbar = page.getByRole("toolbar", { name: "Canvas toolbar" });
  await toolbar.getByRole("button", { name: "View menu" }).click();
  const menu = page.getByRole("menu", { name: "View menu" });
  await menu.getByRole("menuitemcheckbox", { name: "Realistic View", exact: true }).click();
  await toolbar.getByRole("button", { name: "View menu" }).click();
}

async function setShadows(page: Page, mode: "off" | "static" | "orbit") {
  await page.getByRole("button", { name: "Menu", exact: true }).click();
  await page.getByRole("menuitem", { name: "Preferences", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Preferences", exact: true });
  await dialog.getByRole("tab", { name: "Graphics", exact: true }).click();
  await dialog.getByRole("combobox", { name: "Shadows", exact: true }).selectOption(mode);
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
}

async function shadowProbe(page: Page): Promise<ShadowProbe> {
  const raw = await viewport(page).getAttribute("data-shadows");
  if (!raw) throw new Error("the viewport has no shadow probe");
  return JSON.parse(raw) as ShadowProbe;
}

async function redraw(page: Page) {
  await page.keyboard.press("Control+1");
  await expect.poll(async () => (await shadowProbe(page)).mode).toBeDefined();
}

async function setIso(page: Page) {
  await shownTab(page)
    .locator(".view-cube-corner")
    .evaluate((element) => (element as HTMLElement).click());
  await expect
    .poll(async () => {
      const camera = JSON.parse((await viewport(page).getAttribute("data-camera"))!) as {
        position: number[];
        target: number[];
      };
      const offset = camera.position.map((value, index) => value - camera.target[index]);
      const length = Math.hypot(...offset);
      return (offset[0] / length) * -0.5 + (offset[1] / length) * -0.5 + (offset[2] / length) * Math.SQRT1_2;
    })
    .toBeGreaterThan(0.9999);
}

const PLANE: [number, number, number] = [75, 128, 30];
const STATIC_PLATE_SHADOW: [number, number, number] = [96, 155, 0];
const ORBIT_PLATE_SHADOW: [number, number, number] = [96, 101, 0];
const BED: Rgb = [52, 52, 57];
const SHADOWED_BED: Rgb = [34, 34, 37];

test("Realistic View off adds no shadow draw call and no shadow texture", async ({ page }) => {
  test.setTimeout(180_000);
  await page.addInitScript(() => {
    const stats = { draws: 0, created: 0, textures: [] as [number, number, number][] };
    (window as unknown as { glStats: typeof stats }).glStats = stats;
    const proto = WebGL2RenderingContext.prototype as unknown as Record<string, (...args: unknown[]) => unknown>;
    const wrap = (name: string, after: (args: unknown[]) => void) => {
      const original = proto[name];
      if (!original) return;
      proto[name] = function (this: unknown, ...args: unknown[]) {
        after(args);
        return original.apply(this, args);
      };
    };
    for (const name of [
      "drawArrays",
      "drawElements",
      "drawArraysInstanced",
      "drawElementsInstanced",
      "drawRangeElements",
    ])
      wrap(name, () => {
        stats.draws++;
      });
    wrap("createTexture", () => {
      stats.created++;
    });
    wrap("texStorage2D", (args) => {
      if (typeof args[3] === "number" && typeof args[4] === "number")
        stats.textures.push([args[3], args[4], Number(args[2])]);
    });
    wrap("texImage2D", (args) => {
      if (args.length >= 9 && typeof args[3] === "number" && typeof args[4] === "number")
        stats.textures.push([args[3], args[4], Number(args[2])]);
    });
  });
  await openApp(page);
  await importAppFixture(page, "shapes.3mf", fixture("shapes.3mf"));
  await setView(page, "Top");
  const reset = () =>
    page.evaluate(() => {
      const stats = (window as unknown as { glStats: GlStats }).glStats;
      stats.draws = 0;
      stats.created = 0;
      stats.textures = [];
    });
  const stats = () => page.evaluate(() => (window as unknown as { glStats: GlStats }).glStats);
  await reset();
  await redraw(page);
  await expect.poll(async () => (await stats()).draws).toBeGreaterThan(0);
  const off = await stats();
  expect(off.created).toBe(0);
  expect(off.textures.filter(([w, h]) => w === 2048 && h === 2048)).toEqual([]);
  expect((await shadowProbe(page)).mode).toBe("off");
  expect((await shadowProbe(page)).passes).toBe(0);

  await toggleRealistic(page);
  await reset();
  await redraw(page);
  await expect.poll(async () => (await stats()).draws).toBeGreaterThan(0);
  const realisticOff = await stats();
  expect(realisticOff.draws).toBe(off.draws);
  expect(realisticOff.created).toBe(0);
  expect(realisticOff.textures).toEqual([]);

  await reset();
  await setShadows(page, "static");
  await expectPixel(page, STATIC_PLATE_SHADOW, SHADOWED_BED, "static shadow appears");
  const staticStats = await stats();
  expect(staticStats.draws).toBeGreaterThan(off.draws);
  expect(staticStats.created).toBeGreaterThan(0);
  expect(staticStats.textures.some(([w, h]) => w === 2048 && h === 2048)).toBe(true);

  await toggleRealistic(page);
  await reset();
  await redraw(page);
  await expect.poll(async () => (await stats()).draws).toBeGreaterThan(0);
  const offAgain = await stats();
  expect(offAgain.draws).toBe(off.draws);
  expect(offAgain.created).toBe(0);
  expect(offAgain.textures).toEqual([]);
});

test("Static shadows use the fixed world light, darken the plate and cache the map", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  await importAppFixture(page, "shapes.3mf", fixture("shapes.3mf"));
  await setView(page, "Top");
  await toggleRealistic(page);
  await setShadows(page, "static");
  await expectPixel(page, PLANE, [213, 112, 80], "static light plane");
  await expectPixel(page, STATIC_PLATE_SHADOW, SHADOWED_BED, "static plate shadow");
  await expectPixel(page, ORBIT_PLATE_SHADOW, BED, "static lit plate");
  await setIso(page);
  await expectPixel(page, PLANE, [191, 92, 62], "static iso plane");
  const first = await shadowProbe(page);
  expect(first.mode).toBe("static");
  expect(first.passes).toBe(1);
  expect(first.texture).toBe(true);
  await setView(page, "Top");
  expect((await shadowProbe(page)).passes).toBe(1);
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  await expect(page.getByText("Object operations", { exact: true })).toBeVisible();
  expect((await shadowProbe(page)).passes).toBe(1);
  await openGizmo(page, "Move");
  const path = await moveArrow(page, "x", [1, 0, 0], 10, [75, 128, 15], [30, 30, 30]);
  await drag(page, path);
  await page.mouse.up();
  await expect.poll(async () => (await shadowProbe(page)).passes).toBeGreaterThan(1);
});

test("Orbit shadows follow the camera light and redraw on camera moves", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  await importAppFixture(page, "shapes.3mf", fixture("shapes.3mf"));
  await setView(page, "Top");
  await toggleRealistic(page);
  await setShadows(page, "orbit");
  await expectPixel(page, PLANE, [203, 105, 74], "orbit light plane");
  await expectPixel(page, ORBIT_PLATE_SHADOW, SHADOWED_BED, "orbit plate shadow");
  await expectPixel(page, STATIC_PLATE_SHADOW, BED, "orbit lit plate");
  const first = await shadowProbe(page);
  expect(first.mode).toBe("orbit");
  expect(first.passes).toBe(1);
  await setIso(page);
  await expectPixel(page, PLANE, [197, 96, 64], "orbit iso plane");
  await expect.poll(async () => (await shadowProbe(page)).passes).toBe(2);
  await setView(page, "Top");
  await expect.poll(async () => (await shadowProbe(page)).passes).toBe(3);
  await page.keyboard.press("Control+3");
  await expect
    .poll(async () => {
      const light = (await shadowProbe(page)).light;
      if (!light) return Number.POSITIVE_INFINITY;
      return Math.max(Math.abs(light[0] + 0.4574957), Math.abs(light[1] + 0.7624929), Math.abs(light[2] - 0.4574957));
    })
    .toBeLessThan(1e-4);
});

test("non-printable objects cast no shadow", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  await importAppFixture(page, "shapes.3mf", fixture("shapes.3mf"));
  await setView(page, "Top");
  await toggleRealistic(page);
  await setShadows(page, "static");
  await expectPixel(page, STATIC_PLATE_SHADOW, SHADOWED_BED, "printable cube casts");
  const row = page.getByTestId("object-list").getByRole("treeitem").nth(1);
  await row.click();
  await page.keyboard.press("v");
  await expect.poll(async () => (await row.getAttribute("class")) ?? "").toMatch(/unprintable/);
  await expectPixel(page, STATIC_PLATE_SHADOW, BED, "unprintable cube casts no shadow");
  await page.keyboard.press("v");
  await expect.poll(async () => (await row.getAttribute("class")) ?? "").not.toMatch(/unprintable/);
  await expectPixel(page, STATIC_PLATE_SHADOW, SHADOWED_BED, "printable cube casts again");
});

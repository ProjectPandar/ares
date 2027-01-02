import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { project, setView } from "./groupTransformPointer";
import { canvas, viewport } from "./groupTransformSupport";
import { importAppFixture, openApp } from "./platerOpsOracle";
import { ssaoFactor } from "./ssaoExpectation";

const fixture = (name: string) =>
  readFileSync(fileURLToPath(new URL(`../../tests/parity/plater-shading/${name}`, import.meta.url)));
type Rgb = [number, number, number];
type GlStats = { draws: number; created: number; textures: [number, number, number][] };
type EdgeCandidate = { x: number; y: number; min: Rgb; max: Rgb };

async function setIso(page: Page) {
  await page
    .locator(".tab-pane:not([hidden]) .view-cube-corner")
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

async function toggleRealistic(page: Page) {
  const toolbar = page.getByRole("toolbar", { name: "Canvas toolbar" });
  await toolbar.getByRole("button", { name: "View menu" }).click();
  const menu = page.getByRole("menu", { name: "View menu" });
  await menu.getByRole("menuitemcheckbox", { name: "Realistic View", exact: true }).click();
  await toolbar.getByRole("button", { name: "View menu" }).click();
}

async function toggleSsao(page: Page, enabled: boolean) {
  await page.getByRole("button", { name: "Menu", exact: true }).click();
  await page.getByRole("menuitem", { name: "Preferences", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Preferences", exact: true });
  await dialog.getByRole("tab", { name: "Graphics", exact: true }).click();
  const box = dialog.getByRole("checkbox", { name: "SSAO ambient occlusion", exact: true });
  if (enabled) await box.check();
  else await box.uncheck();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
}

async function toggleFxaa(page: Page, enabled: boolean) {
  await page.getByRole("button", { name: "Menu", exact: true }).click();
  await page.getByRole("menuitem", { name: "Preferences", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Preferences", exact: true });
  await dialog.getByRole("tab", { name: "Graphics", exact: true }).click();
  const box = dialog.getByRole("checkbox", { name: "FXAA post-processing", exact: true });
  if (enabled) await box.check();
  else await box.uncheck();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
}

async function redraw(page: Page) {
  await page.keyboard.press("Control+1");
  await expect.poll(async () => (await viewport(page).getAttribute("data-drawing")) === null).toBe(true);
}

async function canvasHash(page: Page) {
  return canvas(page).evaluate((node) => {
    const source = node as HTMLCanvasElement;
    const copy = document.createElement("canvas");
    copy.width = source.width;
    copy.height = source.height;
    const context = copy.getContext("2d")!;
    context.drawImage(source, 0, 0);
    const data = context.getImageData(0, 0, source.width, source.height).data;
    let hash = 0x811c9dc5;
    for (let index = 0; index < data.length; index += 4) {
      for (let channel = 0; channel < 3; channel++) hash = Math.imul(hash ^ data[index + channel], 0x01000193) >>> 0;
    }
    return hash;
  });
}

async function edgeCandidates(page: Page): Promise<EdgeCandidate[]> {
  return canvas(page).evaluate((node) => {
    const source = node as HTMLCanvasElement;
    const copy = document.createElement("canvas");
    copy.width = source.width;
    copy.height = source.height;
    const context = copy.getContext("2d")!;
    context.drawImage(source, 0, 0);
    const { width, height } = source;
    const data = context.getImageData(0, 0, width, height).data;
    const at = (x: number, y: number) => {
      const i = (y * width + x) * 4;
      return [data[i], data[i + 1], data[i + 2]] as [number, number, number];
    };
    const face: [number, number, number] = [192, 93, 62];
    const out: EdgeCandidate[] = [];
    for (let y = 2; y < height - 2 && out.length < 48; y++) {
      for (let x = 2; x < width - 2 && out.length < 48; x++) {
        if (at(x, y).some((value, channel) => value !== face[channel])) continue;
        const neighbors: [number, number, number][] = [];
        for (let dy = -1; dy <= 1; dy++)
          for (let dx = -1; dx <= 1; dx++) if (dx !== 0 || dy !== 0) neighbors.push(at(x + dx, y + dy));
        if (!neighbors.some((value) => value.some((channel, index) => channel !== face[index]))) continue;
        const min = [0, 1, 2].map((channel) => Math.min(...neighbors.map((value) => value[channel]))) as Rgb;
        const max = [0, 1, 2].map((channel) => Math.max(...neighbors.map((value) => value[channel]))) as Rgb;
        out.push({ x, y, min, max });
      }
    }
    return out;
  });
}

async function pixelsAt(page: Page, points: readonly [number, number][]): Promise<Rgb[]> {
  return canvas(page).evaluate((node, coords) => {
    const source = node as HTMLCanvasElement;
    const copy = document.createElement("canvas");
    copy.width = source.width;
    copy.height = source.height;
    const context = copy.getContext("2d")!;
    context.drawImage(source, 0, 0);
    return coords.map(([x, y]) => {
      const data = context.getImageData(x, y, 1, 1).data;
      return [data[0], data[1], data[2]] as [number, number, number];
    });
  }, points);
}

test("both post options off leave the draw calls, textures and picture unchanged", async ({ page }) => {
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
  await importAppFixture(page, "rotated-cube.3mf", fixture("rotated-cube.3mf"));
  await setView(page, "Top");
  const reset = () =>
    page.evaluate(() => {
      const stats = (window as unknown as { glStats: GlStats }).glStats;
      stats.draws = 0;
      stats.created = 0;
      stats.textures = [];
    });
  const stats = () => page.evaluate(() => (window as unknown as { glStats: GlStats }).glStats);
  const before = await canvasHash(page);
  await reset();
  await redraw(page);
  await expect.poll(async () => (await stats()).draws).toBeGreaterThan(0);
  const off = await stats();
  expect(off.created).toBe(0);
  expect(off.textures).toEqual([]);
  expect(JSON.parse((await viewport(page).getAttribute("data-post"))!)).toMatchObject({ fxaa: false, target: false });

  await reset();
  await toggleFxaa(page, true);
  const allocated = await stats();
  expect(allocated.created).toBeGreaterThan(0);
  expect(allocated.textures.length).toBeGreaterThan(0);
  expect(JSON.parse((await viewport(page).getAttribute("data-post"))!)).toMatchObject({ fxaa: true, target: false });
  await reset();
  await redraw(page);
  await expect.poll(async () => (await stats()).draws).toBeGreaterThan(off.draws);
  expect(await canvasHash(page)).not.toBe(before);

  await toggleFxaa(page, false);
  await reset();
  await redraw(page);
  await expect.poll(async () => (await stats()).draws).toBeGreaterThan(0);
  const again = await stats();
  expect(again.draws).toBe(off.draws);
  expect(again.created).toBe(0);
  expect(again.textures).toEqual([]);
  expect(JSON.parse((await viewport(page).getAttribute("data-post"))!)).toMatchObject({ fxaa: false, target: false });
  expect(await canvasHash(page)).toBe(before);
});

test("FXAA turns a hard diagonal cube edge into an intermediate colour", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "rotated-cube.3mf", fixture("rotated-cube.3mf"));
  await setView(page, "Top");
  const center = await projectPoint(page, [110, 110, 9.9]);
  const centerOff = (await pixelsAt(page, [center]))[0];
  expect(centerOff).toEqual([192, 93, 62]);
  const candidates = await edgeCandidates(page);
  expect(candidates.length).toBeGreaterThan(0);
  await toggleFxaa(page, true);
  await expect.poll(async () => JSON.parse((await viewport(page).getAttribute("data-post"))!).fxaa).toBe(true);
  const colors = await pixelsAt(
    page,
    candidates.map(({ x, y }) => [x, y]),
  );
  expect((await pixelsAt(page, [center]))[0]).toEqual(centerOff);
  const face: Rgb = [192, 93, 62];
  let found: { candidate: EdgeCandidate; color: Rgb } | null = null;
  for (const [index, candidate] of candidates.entries()) {
    const color = colors[index];
    if (color.every((value, channel) => value === face[channel])) continue;
    if (color.every((value, channel) => value >= candidate.min[channel] && value <= candidate.max[channel])) {
      found = { candidate, color };
      break;
    }
  }
  expect(found, "an edge pixel that was pure face colour without FXAA is a bounded blend with FXAA").not.toBeNull();
});

test("SSAO darkens a concave corner and leaves the flat face unchanged from ssao.fs", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "step-part.3mf", fixture("step-part.3mf"));
  await setIso(page);
  await toggleRealistic(page);
  const flat: [number, number, number] = [102, 110, 5];
  const corner: [number, number, number] = [104.5, 107, 5];
  const flatOff = (await pixelsAt(page, [await projectPoint(page, flat)]))[0];
  const cornerOff = (await pixelsAt(page, [await projectPoint(page, corner)]))[0];
  expect(flatOff).toEqual([197, 96, 64]);
  expect(cornerOff).toEqual([197, 96, 64]);
  await toggleSsao(page, true);
  await expect.poll(async () => JSON.parse((await viewport(page).getAttribute("data-post"))!).ssao).toBe(true);
  await expect
    .poll(async () =>
      Math.max(
        ...(await pixelsAt(page, [await projectPoint(page, flat)]))
          .flat()
          .map((v, i) => Math.abs(v - [197, 96, 64][i % 3])),
      ),
    )
    .toBeLessThanOrEqual(2);
  const [x, y] = await projectPoint(page, corner);
  const camera = JSON.parse((await viewport(page).getAttribute("data-camera"))!) as {
    position: number[];
    target: number[];
    up: number[];
    zoom: number;
  };
  const size = await canvas(page).evaluate((node) => ({
    width: (node as HTMLCanvasElement).width,
    height: (node as HTMLCanvasElement).height,
  }));
  const { factor } = ssaoFactor(camera, size.width, size.height, x, y);
  const expected: Rgb = [197, 96, 64].map((value) => Math.round(value * factor)) as Rgb;
  expect(expected[0]).toBeLessThan(197);
  await expect
    .poll(
      async () => {
        const got = (await pixelsAt(page, [[x, y]]))[0];
        return Math.max(...got.map((value, index) => Math.abs(value - expected[index])));
      },
      `concave corner expected ${expected} from ssao.fs factor ${factor.toFixed(4)}`,
    )
    .toBeLessThanOrEqual(4);
});

async function projectPoint(page: Page, world: readonly [number, number, number]): Promise<[number, number]> {
  const point = await project(page, world);
  const source = await canvas(page).evaluate((node) => {
    const rect = (node as HTMLCanvasElement).getBoundingClientRect();
    return {
      width: rect.width,
      height: rect.height,
      pixelWidth: (node as HTMLCanvasElement).width,
      pixelHeight: (node as HTMLCanvasElement).height,
    };
  });
  return [
    Math.round((point[0] / source.width) * source.pixelWidth),
    Math.round((point[1] / source.height) * source.pixelHeight),
  ];
}

test("SSAO and FXAA share the target and both passes run together", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "step-part.3mf", fixture("step-part.3mf"));
  await setIso(page);
  await toggleRealistic(page);
  await toggleSsao(page, true);
  await toggleFxaa(page, true);
  await expect
    .poll(async () => JSON.parse((await viewport(page).getAttribute("data-post"))!))
    .toMatchObject({ ssao: true, fxaa: true, target: true });
  const corner: [number, number, number] = [104.5, 107, 5];
  const pixel = (await pixelsAt(page, [await projectPoint(page, corner)]))[0];
  expect(pixel[0]).toBeLessThan(180);
});

test("SSAO is gated by Realistic View, clears when off and survives resizing", async ({ page }) => {
  test.setTimeout(120_000);
  await openApp(page);
  await importAppFixture(page, "step-part.3mf", fixture("step-part.3mf"));
  await setIso(page);
  const before = await canvasHash(page);
  await toggleSsao(page, true);
  await expect
    .poll(async () => JSON.parse((await viewport(page).getAttribute("data-post"))!))
    .toMatchObject({
      ssao: false,
      target: false,
    });
  expect(await canvasHash(page)).toBe(before);
  await toggleRealistic(page);
  await expect
    .poll(async () => JSON.parse((await viewport(page).getAttribute("data-post"))!))
    .toMatchObject({
      ssao: true,
      target: true,
    });
  await toggleSsao(page, false);
  await expect
    .poll(async () => JSON.parse((await viewport(page).getAttribute("data-post"))!))
    .toMatchObject({
      ssao: false,
      target: false,
    });
  const baseline = await canvasHash(page);
  expect(baseline).not.toBe(before);
  await toggleSsao(page, true);
  await expect
    .poll(async () => JSON.parse((await viewport(page).getAttribute("data-post"))!))
    .toMatchObject({
      ssao: true,
      target: true,
    });
  const background = await pixelsAt(page, [[5, 5]]);
  const flat: [number, number, number] = [102, 110, 5];
  expect((await pixelsAt(page, [await projectPoint(page, flat)]))[0]).toEqual([197, 96, 64]);
  await toggleSsao(page, false);
  await expect
    .poll(async () => JSON.parse((await viewport(page).getAttribute("data-post"))!))
    .toMatchObject({
      ssao: false,
      target: false,
    });
  expect(await canvasHash(page)).toBe(baseline);
  await toggleSsao(page, true);
  await page.setViewportSize({ width: 1280, height: 800 });
  await expect.poll(async () => (await viewport(page).getAttribute("data-drawing")) === null).toBe(true);
  await expect
    .poll(async () => JSON.parse((await viewport(page).getAttribute("data-post"))!))
    .toMatchObject({
      ssao: true,
      target: true,
    });
  expect((await pixelsAt(page, [await projectPoint(page, flat)]))[0]).toEqual([197, 96, 64]);
  expect((await pixelsAt(page, [[5, 5]]))[0]).toEqual(background[0]);
  const corner: [number, number, number] = [104.5, 107, 5];
  const got = (await pixelsAt(page, [await projectPoint(page, corner)]))[0];
  expect(got[0]).toBeLessThan(190);
  expect(got[0]).toBeGreaterThan(120);
});

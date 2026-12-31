// Exclude areas, plate name, Preview and plate pictures (PartPlate.cpp:5114-5178,2012-2026,4309-4357; GLCanvas3D.cpp:7270-7271).
import { mkdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strFromU8, strToU8, unzipSync } from "fflate";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { project } from "./mixedFilamentProject";
import { downloadProjectFile } from "./projectDownload";
import { pngPixels } from "./platePictureArchive";
import { saveProjectFixture } from "./saveProjectFixture";
import { shownTab } from "./shownTab";

test.use({ firstRunConfig: false });
const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/bed-rest/`;
const INSTALLED = { BBL: { "Bambu Lab P1S": ["0.4"] } };

async function developerConfig(page: Page) {
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
    },
    { ...FIRST_RUN_CONFIG, mode: "advanced", installedPrinters: INSTALLED, developerMode: true },
  );
}
async function openFixture(page: Page, path: string) {
  await page.goto("/?probes=1");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("button", { name: "Light theme", exact: true }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Bambu Lab P1S", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
}
const viewport = (page: Page) => shownTab(page).getByTestId("viewport").first();
const settled = (page: Page) => expect(viewport(page)).not.toHaveAttribute("data-drawing");
async function viewTop(page: Page) {
  await page.keyboard.press("ControlOrMeta+1");
  await settled(page);
}
async function pixelAt(page: Page, point: [number, number, number]) {
  await settled(page);
  const container = viewport(page);
  const camera = JSON.parse((await container.getAttribute("data-camera"))!) as {
    position: number[];
    target: number[];
    viewUp: number[];
    zoom: number;
  };
  const box = (await container.locator("canvas").boundingBox())!;
  const sub = (a: number[], b: number[]) => a.map((v, i) => v - b[i]);
  const dot = (a: number[], b: number[]) => a.reduce((s, v, i) => s + v * b[i], 0);
  const cross = (a: number[], b: number[]) => [
    a[1] * b[2] - a[2] * b[1],
    a[2] * b[0] - a[0] * b[2],
    a[0] * b[1] - a[1] * b[0],
  ];
  const norm = (a: number[]) => {
    const n = Math.hypot(...a);
    return a.map((v) => v / n);
  };
  const forward = norm(sub(camera.target, camera.position));
  const up = norm(camera.viewUp);
  const right = norm(cross(forward, up));
  const d = sub(point, camera.position);
  const depth = dot(d, forward);
  const tan = Math.tan((35 * Math.PI) / 360);
  const ndcX = (dot(d, right) / (depth * tan * (box.width / box.height))) * camera.zoom;
  const ndcY = (dot(d, up) / (depth * tan)) * camera.zoom;
  const x = ((ndcX + 1) / 2) * box.width;
  const y = ((1 - ndcY) / 2) * box.height;
  return container.locator("canvas").evaluate(
    async (canvas: HTMLCanvasElement, [px, py, width]) => {
      const scale = canvas.width / width;
      const bitmap = await createImageBitmap(canvas, Math.round(px * scale), Math.round(py * scale), 1, 1);
      const out = new OffscreenCanvas(1, 1);
      const ctx = out.getContext("2d")!;
      ctx.drawImage(bitmap, 0, 0);
      return [...ctx.getImageData(0, 0, 1, 1).data.slice(0, 3)] as [number, number, number];
    },
    [x, y, box.width],
  );
}
async function countColor(page: Page, target: number[], tolerance = 12) {
  await settled(page);
  return viewport(page)
    .locator("canvas")
    .evaluate(
      (canvas: HTMLCanvasElement, [color, tol]: [number[], number]) => {
        const context = document.createElement("canvas").getContext("2d")!;
        context.canvas.width = canvas.width;
        context.canvas.height = canvas.height;
        context.drawImage(canvas, 0, 0);
        const data = context.getImageData(0, 0, canvas.width, canvas.height).data;
        let count = 0;
        for (let index = 0; index < data.length; index += 4)
          if (
            Math.abs(data[index] - color[0]) <= tol &&
            Math.abs(data[index + 1] - color[1]) <= tol &&
            Math.abs(data[index + 2] - color[2]) <= tol
          )
            count += 1;
        return count;
      },
      [target, tolerance] as [number[], number],
    );
}

async function countPlateColor(page: Page, plate: number, target: number[], tolerance = 3) {
  await settled(page);
  const container = viewport(page);
  const camera = JSON.parse((await container.getAttribute("data-camera"))!) as {
    position: number[];
    target: number[];
    viewUp: number[];
    zoom: number;
  };
  const shape = JSON.parse((await container.getAttribute("data-bed"))!) as { polygon: [number, number][] };
  const origins = JSON.parse((await container.getAttribute("data-plates"))!) as { origins: [number, number][] };
  const [ox, oy] = origins.origins[plate];
  const box = (await container.locator("canvas").boundingBox())!;
  const sub = (a: number[], b: number[]) => a.map((v, i) => v - b[i]);
  const dot = (a: number[], b: number[]) => a.reduce((s, v, i) => s + v * b[i], 0);
  const cross = (a: number[], b: number[]) => [
    a[1] * b[2] - a[2] * b[1],
    a[2] * b[0] - a[0] * b[2],
    a[0] * b[1] - a[1] * b[0],
  ];
  const norm = (a: number[]) => {
    const n = Math.hypot(...a);
    return a.map((v) => v / n);
  };
  const forward = norm(sub(camera.target, camera.position));
  const up = norm(camera.viewUp);
  const right = norm(cross(forward, up));
  const tan = Math.tan((35 * Math.PI) / 360);
  const points = shape.polygon.map(([x, y]) => {
    const d = sub([x + ox, y + oy, 0], camera.position);
    const depth = dot(d, forward);
    const ndcX = (dot(d, right) / (depth * tan * (box.width / box.height))) * camera.zoom;
    const ndcY = (dot(d, up) / (depth * tan)) * camera.zoom;
    return [((ndcX + 1) / 2) * box.width, ((1 - ndcY) / 2) * box.height];
  });
  return container.locator("canvas").evaluate(
    (canvas: HTMLCanvasElement, [corners, width, color, tol]) => {
      const scale = canvas.width / width;
      const xs = corners.map(([x]) => x);
      const ys = corners.map(([, y]) => y);
      const x0 = Math.max(0, Math.floor((Math.min(...xs) + 4) * scale));
      const x1 = Math.min(canvas.width, Math.ceil((Math.max(...xs) - 4) * scale));
      const top = Math.max(0, Math.floor((Math.min(...ys) + 4) * scale));
      const bottom = Math.min(canvas.height, Math.ceil((Math.max(...ys) - 4) * scale));
      const context = document.createElement("canvas").getContext("2d")!;
      context.canvas.width = canvas.width;
      context.canvas.height = canvas.height;
      context.drawImage(canvas, 0, 0);
      const data = context.getImageData(0, 0, canvas.width, canvas.height).data;
      let count = 0;
      for (let y = top; y < bottom; y++) {
        for (let x = x0; x < x1; x++) {
          const index = (y * canvas.width + x) * 4;
          if (
            Math.abs(data[index] - color[0]) <= tol &&
            Math.abs(data[index + 1] - color[1]) <= tol &&
            Math.abs(data[index + 2] - color[2]) <= tol
          )
            count += 1;
        }
      }
      return count;
    },
    [points, box.width, target, tolerance] as [number[][], number, number[], number],
  );
}

async function orangePlacement(page: Page) {
  await settled(page);
  const container = viewport(page);
  const camera = JSON.parse((await container.getAttribute("data-camera"))!) as {
    position: number[];
    target: number[];
    viewUp: number[];
    zoom: number;
  };
  const shape = JSON.parse((await container.getAttribute("data-bed"))!) as { polygon: [number, number][] };
  const box = (await container.locator("canvas").boundingBox())!;
  const sub = (a: number[], b: number[]) => a.map((v, i) => v - b[i]);
  const dot = (a: number[], b: number[]) => a.reduce((s, v, i) => s + v * b[i], 0);
  const cross = (a: number[], b: number[]) => [
    a[1] * b[2] - a[2] * b[1],
    a[2] * b[0] - a[0] * b[2],
    a[0] * b[1] - a[1] * b[0],
  ];
  const norm = (a: number[]) => {
    const n = Math.hypot(...a);
    return a.map((v) => v / n);
  };
  const forward = norm(sub(camera.target, camera.position));
  const up = norm(camera.viewUp);
  const right = norm(cross(forward, up));
  const tan = Math.tan((35 * Math.PI) / 360);
  const projectPoint = ([x, y, z]: number[]) => {
    const d = sub([x, y, z], camera.position);
    const depth = dot(d, forward);
    const ndcX = (dot(d, right) / (depth * tan * (box.width / box.height))) * camera.zoom;
    const ndcY = (dot(d, up) / (depth * tan)) * camera.zoom;
    return [((ndcX + 1) / 2) * box.width, ((1 - ndcY) / 2) * box.height];
  };
  const points = shape.polygon.map(([x, y]) => projectPoint([x, y, 0]));
  return container.locator("canvas").evaluate(
    (canvas: HTMLCanvasElement, [corners, width]) => {
      const scale = canvas.width / width;
      const xs = corners.map(([x]) => x);
      const ys = corners.map(([, y]) => y);
      const left = Math.min(...xs);
      const bedRight = Math.max(...xs);
      const top = Math.min(...ys);
      const bottom = Math.max(...ys);
      const context = document.createElement("canvas").getContext("2d")!;
      context.canvas.width = canvas.width;
      context.canvas.height = canvas.height;
      context.drawImage(canvas, 0, 0);
      const data = context.getImageData(0, 0, canvas.width, canvas.height).data;
      let outsideRight = 0;
      let onBed = 0;
      for (let y = 0; y < canvas.height; y++) {
        const cssY = y / scale;
        for (let x = 0; x < canvas.width; x++) {
          const index = (y * canvas.width + x) * 4;
          if (
            Math.abs(data[index] - 242) > 8 ||
            Math.abs(data[index + 1] - 117) > 8 ||
            Math.abs(data[index + 2] - 78) > 8
          )
            continue;
          const cssX = x / scale;
          if (cssX > bedRight + 1 && cssY >= top - 1 && cssY <= bottom + 1) outsideRight += 1;
          if (cssX >= left && cssX <= bedRight && cssY >= top && cssY <= bottom) onBed += 1;
        }
      }
      return { outsideRight, onBed };
    },
    [points, box.width] as [number[][], number],
  );
}

async function countIn(page: Page, color: number[], tolerance: number, x0: number, x1: number) {
  await settled(page);
  return viewport(page)
    .locator("canvas")
    .evaluate(
      (canvas: HTMLCanvasElement, [target, tol, left, right]: [number[], number, number, number]) => {
        const context = document.createElement("canvas").getContext("2d")!;
        context.canvas.width = canvas.width;
        context.canvas.height = canvas.height;
        context.drawImage(canvas, 0, 0);
        const data = context.getImageData(0, 0, canvas.width, canvas.height).data;
        let count = 0;
        const startX = Math.floor(canvas.width * left);
        const endX = Math.floor(canvas.width * right);
        for (let y = 0; y < canvas.height; y++) {
          for (let x = startX; x < endX; x++) {
            const index = (y * canvas.width + x) * 4;
            if (
              Math.abs(data[index] - target[0]) <= tol &&
              Math.abs(data[index + 1] - target[1]) <= tol &&
              Math.abs(data[index + 2] - target[2]) <= tol
            )
              count += 1;
          }
        }
        return count;
      },
      [color, tolerance, x0, x1] as [number[], number, number, number],
    );
}

test("excluded area is drawn selected above the model and hidden from below", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openFixture(
    page,
    project(`${artifacts}exclude.3mf`, () => {}),
  );
  await viewTop(page);
  // bed_exclude_area is 0..18 x 0..28; rounded corner polygon covers (9,14).
  const inside = await pixelAt(page, [9, 14, 0]);
  for (const [value, expected] of inside.map((v, i) => [v, [181, 174, 167][i]] as const))
    expect(Math.abs(value - expected), `exclude pixel ${inside.join(",")}`).toBeLessThanOrEqual(3);
  await page.screenshot({ path: `${artifacts}exclude-top.png` });
  await page.keyboard.press("ControlOrMeta+2");
  await settled(page);
  expect((await pixelAt(page, [9, 14, 0]))[0]).toBe(231);
});

test("plate name draws the orange Untitled label and a plate picture has no bed", async ({ page }, info) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openFixture(
    page,
    project(`${artifacts}name.3mf`, () => {}),
  );
  await viewTop(page);
  expect(await countIn(page, [242, 117, 78], 6, 0, 0.5)).toBeGreaterThan(20);
  const lightNumber = await orangePlacement(page);
  expect(lightNumber.outsideRight).toBeGreaterThan(10);
  expect(lightNumber.onBed).toBe(0);
  expect(await countIn(page, [0, 0, 0], 5, 0, 0.5)).toBe(0);
  await page.getByRole("button", { name: "Dark theme", exact: true }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await viewTop(page);
  const darkNumber = await orangePlacement(page);
  expect(darkNumber.outsideRight).toBeGreaterThan(10);
  expect(darkNumber.onBed).toBe(0);
  await page.screenshot({ path: `${artifacts}plate-number-dark.png` });
  await page.getByRole("button", { name: "Light theme", exact: true }).click();
  await page.screenshot({ path: `${artifacts}plate-name.png` });
  await downloadProjectFile(page, info.outputPath("name-saved.3mf"));
  const archive = unzipSync(readFileSync(info.outputPath("name-saved.3mf")));
  const { pixels, width } = pngPixels(archive["Metadata/plate_1.png"]!);
  expect(pixels[3]).toBe(0);
  expect(pixels[(width * (pixels.length / width / 4 - 1) + width - 1) * 4 + 3]).toBe(0);
});

test("Preview shows the same bed model as Prepare", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openFixture(
    page,
    project(`${artifacts}preview.3mf`, () => {}),
  );
  await viewTop(page);
  const prepare = await pixelAt(page, [128, 262, 0]);
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page).toHaveURL(/#\/preview$/);
  await expect(viewport(page)).toHaveAttribute("data-camera");
  await shownTab(page).getByTestId("view-toolbar").getByRole("button", { name: "Fit to plate" }).click();
  await settled(page);
  await viewTop(page);
  const preview = await pixelAt(page, [128, 262, 0]);
  for (const [actual, expected] of [
    [prepare, [66, 68, 68]],
    [preview, [66, 68, 68]],
  ] as const)
    for (let index = 0; index < 3; index++) expect(Math.abs(actual[index] - expected[index])).toBeLessThanOrEqual(6);
});

test("two plates keep their own bed types for the bed-type texture", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  const archive = unzipSync(saveProjectFixture());
  let settings = strFromU8(archive["Metadata/model_settings.config"]!);
  const plates = settings.split("</plate>");
  plates[1] += '<metadata key="bed_type" value="Textured PEI Plate"/>';
  settings = plates.join("</plate>");
  archive["Metadata/model_settings.config"] = strToU8(settings);
  const path = `${artifacts}two-bed-types.3mf`;
  const { zipSync } = await import("fflate");
  const { writeFileSync } = await import("node:fs");
  writeFileSync(path, zipSync(archive));
  await openFixture(page, path);
  await page.getByRole("treeitem", { name: /^Plate 2\b/ }).click();
  await viewTop(page);
  await expect.poll(() => countColor(page, [179, 179, 179], 8)).toBeGreaterThan(1500);
  const origins = JSON.parse((await viewport(page).getAttribute("data-plates"))!).origins as [number, number][];
  const pei = await pixelAt(page, [origins[1][0] + 15, origins[1][1] + 86, 0]);
  expect(Math.abs(pei[0] - 179)).toBeLessThan(10);
  await page.getByRole("treeitem", { name: /^Plate 1\b/ }).click();
  await viewTop(page);
  const cool = await pixelAt(page, [origins[0][0] + 15, origins[0][1] + 86, 0]);
  expect(Math.abs(cool[0] - 179)).toBeGreaterThan(10);
});

test("plate names and numbers keep a stable texture count across 50 plate edits", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  const archive = unzipSync(saveProjectFixture());
  const path = `${artifacts}memory.3mf`;
  const { zipSync } = await import("fflate");
  const { writeFileSync } = await import("node:fs");
  writeFileSync(path, zipSync(archive));
  await openFixture(page, path);
  await viewTop(page);
  await expect(viewport(page)).toHaveAttribute("data-textures");
  const before = Number(await viewport(page).getAttribute("data-textures"));
  for (let edit = 0; edit < 50; edit++) {
    await page.getByRole("treeitem", { name: new RegExp(`^Plate ${(edit % 2) + 1}\\b`) }).click();
    await settled(page);
  }
  const after = Number(await viewport(page).getAttribute("data-textures"));
  expect(after).toBe(before);
});

test("two plates both show their grid, the unselected one in LINE_TOP_COLOR", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  const path = `${artifacts}two-grid.3mf`;
  const { writeFileSync } = await import("node:fs");
  writeFileSync(path, saveProjectFixture());
  await openFixture(page, path);
  await viewTop(page);
  expect(await countPlateColor(page, 1, [227, 227, 227])).toBeGreaterThan(100);
  expect(await countPlateColor(page, 0, [135, 139, 136])).toBeGreaterThan(100);
  await page.screenshot({ path: `${artifacts}two-plates-grid.png` });
  await page.getByRole("button", { name: "Dark theme", exact: true }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await viewTop(page);
  expect(await countPlateColor(page, 1, [110, 110, 118])).toBeGreaterThan(100);
  expect(await countPlateColor(page, 0, [76, 76, 85])).toBeGreaterThan(100);
  await page.screenshot({ path: `${artifacts}two-plates-grid-dark.png` });
});

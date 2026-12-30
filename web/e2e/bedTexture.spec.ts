// PartPlate logo and BBL bed-type/cali textures (`PartPlate.cpp:1922-2000,8895-9058`).
import { mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { project } from "./mixedFilamentProject";
import { shownTab } from "./shownTab";

test.use({ firstRunConfig: false });
const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/bed-texture/`;
const INSTALLED = {
  BBL: {
    "Bambu Lab P1S": ["0.4"],
    "Bambu Lab H2D": ["0.4"],
    "Bambu Lab A1 mini": ["0.4"],
  },
  Custom: { "Generic Klipper Printer": ["0.4"] },
};
const BED = "67,69,69";
const MODEL = [66, 68, 68];
const GREY = [179, 179, 179];
const RED = [255, 0, 0];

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
}
async function choosePrinter(page: Page, name: string) {
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name, exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
}
const viewport = (page: Page) => shownTab(page).getByTestId("viewport").first();
const settled = (page: Page) => expect(viewport(page)).not.toHaveAttribute("data-drawing");
async function view(page: Page, name: "Top" | "Bottom") {
  await page.keyboard.press(name === "Top" ? "ControlOrMeta+1" : "ControlOrMeta+2");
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
const rgb = ([r, g, b]: [number, number, number]) => `${r},${g},${b}`;
const close = (actual: [number, number, number], expected: number[], tolerance = 5) =>
  actual.every((value, index) => Math.abs(value - expected[index]) <= tolerance);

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
        for (let index = 0; index < data.length; index += 4) {
          if (
            Math.abs(data[index] - color[0]) <= tol &&
            Math.abs(data[index + 1] - color[1]) <= tol &&
            Math.abs(data[index + 2] - color[2]) <= tol
          )
            count += 1;
        }
        return count;
      },
      [target, tolerance] as [number[], number],
    );
}

test("BBL P1S shows the bed-type logo and hides it from below", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openFixture(
    page,
    project(`${artifacts}bed.3mf`, () => {}),
  );
  await choosePrinter(page, "Bambu Lab P1S");
  await page.getByRole("button", { name: "Plate type", exact: true }).click();
  await page.getByRole("menuitemradio", { name: "Textured PEI Plate", exact: true }).click();
  await view(page, "Top");
  await expect.poll(() => countColor(page, GREY)).toBeGreaterThan(1500);
  await page.screenshot({ path: `${artifacts}bedtype-top.png` });
  await view(page, "Bottom");
  // The plate icon column stays visible from below and shares the texture grey; the bed-type
  // logo itself is hidden, so the count drops well below the top view.
  expect(await countColor(page, GREY)).toBeLessThan(1500);
});

test("a custom printer logo texture is drawn over the flat bed and hidden from below", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  const red = `${artifacts}red.svg`;
  writeFileSync(
    red,
    '<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="#ff0000"/></svg>',
  );
  await developerConfig(page);
  await openFixture(
    page,
    project(`${artifacts}bed-logo.3mf`, () => {}),
  );
  await choosePrinter(page, "Generic Klipper Printer");
  await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  const settings = page.getByRole("dialog", { name: "Printer settings", exact: true });
  await settings.getByRole("button", { name: "Set...", exact: true }).click();
  const bed = page.getByRole("dialog", { name: "Bed Shape", exact: true });
  await bed.getByLabel("Load texture").setInputFiles(red);
  await expect(bed.getByTestId("bed-texture-name")).toHaveText("red.svg");
  await bed.getByRole("button", { name: "OK", exact: true }).click();
  await expect(bed).toHaveCount(0);
  await settings.locator("header button.close").first().click();
  await expect(settings).toHaveCount(0);
  await view(page, "Top");
  await expect.poll(() => countColor(page, RED)).toBeGreaterThan(50);
  await page.screenshot({ path: `${artifacts}custom-logo-top.png` });
  await view(page, "Bottom");
  expect(await countColor(page, RED)).toBe(0);
});

test("broken bed-type textures leave the bed base without an overlay", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await page.route("**/files/images/*.svg", (route) => route.fulfill({ status: 404, body: "missing" }));
  await openFixture(
    page,
    project(`${artifacts}bed-broken.3mf`, () => {}),
  );
  await choosePrinter(page, "Bambu Lab P1S");
  await page.getByRole("button", { name: "Plate type", exact: true }).click();
  await page.getByRole("menuitemradio", { name: "Textured PEI Plate", exact: true }).click();
  await view(page, "Top");
  const point = await pixelAt(page, [15, 86, 0]);
  expect(close(point, MODEL)).toBe(true);
  expect(close(point, GREY)).toBe(false);
  const center = await pixelAt(page, [128, 128, 0]);
  expect(close(center, MODEL)).toBe(true);
  expect(rgb(center)).not.toBe(BED);
});

test("H2D and A1 mini draw the bed-type parts their printer model names", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openFixture(
    page,
    project(`${artifacts}bed-parts.3mf`, () => {}),
  );
  await choosePrinter(page, "Bambu Lab H2D");
  await page.getByRole("button", { name: "Plate type", exact: true }).click();
  await page.getByRole("menuitemradio", { name: "Textured PEI Plate", exact: true }).click();
  await view(page, "Top");
  await expect.poll(() => countColor(page, GREY)).toBeGreaterThan(1500);
  await page.screenshot({ path: `${artifacts}h2d-top.png` });
  await choosePrinter(page, "Bambu Lab A1 mini");
  await page.getByRole("button", { name: "Plate type", exact: true }).click();
  await page.getByRole("menuitemradio", { name: "Textured PEI Plate", exact: true }).click();
  await view(page, "Top");
  await expect.poll(() => countColor(page, GREY)).toBeGreaterThan(200);
  await page.screenshot({ path: `${artifacts}a1-mini-top.png` });
});

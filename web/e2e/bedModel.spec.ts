// Bed3D bed model (`3DBed.cpp`): offset, light/dark colour, bottom hiding and flat fallback.
import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { project } from "./mixedFilamentProject";
import { shownTab } from "./shownTab";

test.use({ firstRunConfig: false });

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/bed-model/`;
const INSTALLED_PRINTERS = {
  BBL: { "Bambu Lab P1S": ["0.4"] },
  Custom: { "Generic Klipper Printer": ["0.4"] },
};
const BG = "231,231,231";
const BED_LIGHT = "67,69,69";
const MODEL_LIGHT = [66, 68, 68];
const MODEL_DARK = [52, 52, 57];

async function developerConfig(page: Page) {
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
    },
    { ...FIRST_RUN_CONFIG, mode: "advanced", installedPrinters: INSTALLED_PRINTERS, developerMode: true },
  );
}

async function openFixture(page: Page, path: string) {
  await page.goto("/?probes=1");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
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

/** Screen pixel (container CSS coordinates) for a world point under the current viewport camera. */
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
    async (canvas: HTMLCanvasElement, [px, py, cssWidth]) => {
      const scale = canvas.width / cssWidth;
      const bitmap = await createImageBitmap(canvas, Math.round(px * scale), Math.round(py * scale), 1, 1);
      const out = new OffscreenCanvas(1, 1);
      const context = out.getContext("2d")!;
      context.drawImage(bitmap, 0, 0);
      return [...context.getImageData(0, 0, 1, 1).data.slice(0, 3)] as [number, number, number];
    },
    [x, y, box.width],
  );
}

const rgb = ([r, g, b]: [number, number, number]) => `${r},${g},${b}`;
const close = (actual: [number, number, number], expected: number[], tolerance = 4) =>
  actual.every((value, index) => Math.abs(value - expected[index]) <= tolerance);

async function openP1S(page: Page, intercept?: (page: Page) => Promise<void>) {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  if (intercept) await intercept(page);
  const input = project(`${artifacts}bed.3mf`, () => {});
  await openFixture(page, input);
  await choosePrinter(page, "Bambu Lab P1S");
  await page.getByRole("button", { name: "Light theme", exact: true }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  await view(page, "Top");
}

test("P1S bed model shows its surface above the plate and disappears from below", async ({ page }) => {
  await openP1S(page);
  // (128, 262) lies outside the 256 mm printable area but on bbl-3dp-X1.stl.
  const model = await pixelAt(page, [128, 262, 0]);
  expect(close(model, MODEL_LIGHT), `model pixel ${rgb(model)}`).toBe(true);
  expect(rgb(model)).not.toBe(BG);
  await page.screenshot({ path: `${artifacts}model-top-light.png` });
  await view(page, "Bottom");
  const belowModel = await pixelAt(page, [128, 262, 0]);
  const belowBed = await pixelAt(page, [128, 128, 0]);
  expect(rgb(belowModel)).toBe(BG);
  expect(rgb(belowBed)).toBe(BG);
  await page.screenshot({ path: `${artifacts}model-bottom-light.png` });
});

test("dark mode uses Bed3D::DEFAULT_MODEL_COLOR_DARK", async ({ page }) => {
  await openP1S(page);
  const light = await pixelAt(page, [128, 262, 0]);
  await page.getByRole("button", { name: "Dark theme", exact: true }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await settled(page);
  const dark = await pixelAt(page, [128, 262, 0]);
  expect(close(dark, MODEL_DARK), `dark model pixel ${rgb(dark)}`).toBe(true);
  expect(rgb(dark)).not.toBe(rgb(light));
  await page.screenshot({ path: `${artifacts}model-top-dark.png` });
});

test("a printer without a bed model keeps the flat default bed and hides it from below", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openFixture(
    page,
    project(`${artifacts}bed-klipper.3mf`, () => {}),
  );
  await choosePrinter(page, "Generic Klipper Printer");
  await page.getByRole("button", { name: "Light theme", exact: true }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  await view(page, "Top");
  expect(rgb(await pixelAt(page, [128, 128, 0]))).toBe(BED_LIGHT);
  await view(page, "Bottom");
  expect(rgb(await pixelAt(page, [128, 128, 0]))).toBe(BG);
  await page.screenshot({ path: `${artifacts}no-model-bottom.png` });
});

test("an unreadable bed model falls back to the flat default bed", async ({ page }) => {
  await openP1S(page, async (target) => {
    await target.route("**/files/BBL/*.stl", (route) => route.fulfill({ status: 200, body: "not an stl" }));
  });
  expect(rgb(await pixelAt(page, [128, 128, 0]))).toBe(BED_LIGHT);
  expect(rgb(await pixelAt(page, [128, 262, 0]))).toBe(BG);
  await page.screenshot({ path: `${artifacts}broken-model-top.png` });
});

test("the bed model still loads when the plate type changes while the STL request is held", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  let release!: () => void;
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  await page.route("**/files/BBL/*.stl", async (route) => {
    await gate;
    await route.continue();
  });
  await openP1S(page);
  await page.getByRole("button", { name: "Plate type", exact: true }).click();
  await page.getByRole("menuitemradio", { name: "Textured PEI Plate", exact: true }).click();
  release();
  await settled(page);
  const model = await pixelAt(page, [128, 262, 0]);
  expect(close(model, MODEL_LIGHT), `model pixel after plate change ${rgb(model)}`).toBe(true);
  await page.screenshot({ path: `${artifacts}model-after-plate-change.png` });
});

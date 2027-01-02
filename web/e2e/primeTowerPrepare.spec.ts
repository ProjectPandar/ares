import { readFileSync } from "node:fs";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import { pixel, type Point } from "./pixels";
import { poll, settled, viewport } from "./measureFixture";
import { choose } from "./presetSliceHelpers";

const FIXTURE = new URL("../../tests/parity/by-object-filament-header/ordinary-by-layer-tower.3mf", import.meta.url);
const BYTES = new Uint8Array(readFileSync(FIXTURE));

const sub = (a: readonly number[], b: readonly number[]) => a.map((v, i) => v - b[i]);
const dot = (a: readonly number[], b: readonly number[]) => a.reduce((s, v, i) => s + v * b[i], 0);
const cross = (a: readonly number[], b: readonly number[]) => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
const norm = (a: readonly number[]) => {
  const l = Math.hypot(...a);
  return a.map((v) => v / l);
};
async function project(page: import("@playwright/test").Page, point: readonly number[]): Promise<Point> {
  const cam = JSON.parse((await viewport(page).getAttribute("data-camera"))!) as {
    position: number[];
    target: number[];
    viewUp: number[];
    zoom: number;
  };
  const box = (await viewport(page).locator("canvas").boundingBox())!;
  const forward = norm(sub(cam.target, cam.position));
  const right = norm(cross(forward, cam.viewUp));
  const up = cross(right, forward);
  const view = sub(point, cam.position);
  const depth = dot(view, forward);
  const tanY = Math.tan((35 * Math.PI) / 360);
  const tanX = tanY * (box.width / box.height);
  return [
    (((dot(view, right) * cam.zoom) / (depth * tanX) + 1) / 2) * box.width,
    ((1 - (dot(view, up) * cam.zoom) / (depth * tanY)) / 2) * box.height,
  ];
}

function edited(edit: (config: Record<string, unknown>) => void): Uint8Array {
  const entries = unzipSync(BYTES);
  const config = JSON.parse(strFromU8(entries["Metadata/project_settings.config"]!)) as Record<string, unknown>;
  edit(config);
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(config, null, 4));
  return zipSync(entries);
}

const POS: [number, number] = [15, 150];
// From crates/ares-wasm/tests/prime_tower_preview.rs / reference program: size 28.1068 x 28.1068 x 6, filaments [1, 2].
const SIZE = 28.1068;
const HEIGHT = 6;
const rgb = (value: string) => value.split(",").map(Number);

async function openTop(page: import("@playwright/test").Page, bytes: Uint8Array) {
  page.setDefaultTimeout(30_000);
  await openApp(page);
  await importAppFixture(page, "tower.3mf", bytes);
  await poll(async () => (await uiProbe(page)).objects.length).toBeGreaterThan(0);
  await page.getByRole("button", { name: "Fit to plate" }).click();
  await page.keyboard.press("ControlOrMeta+1");
  await poll(async () => viewport(page).getAttribute("data-drawing")).toBe(null);
}

test("Prepare draws one slab per filament colour", async ({ page }) => {
  test.setTimeout(300_000);
  const bytes = edited((config) => {
    config.filament_colour = ["#ff0000", "#0000ff"];
  });
  await openTop(page, bytes);
  const front = await pixel(page, await project(page, [POS[0] + SIZE / 2, POS[1] + SIZE / 4, HEIGHT / 2]));
  const back = await pixel(page, await project(page, [POS[0] + SIZE / 2, POS[1] + (SIZE * 3) / 4, HEIGHT / 2]));
  const [fr, fg, fb] = rgb(front);
  const [br, bg, bb] = rgb(back);
  expect(fr, `front ${front}`).toBeGreaterThan(fg);
  expect(fr, `front ${front}`).toBeGreaterThan(fb);
  expect(bb, `back ${back}`).toBeGreaterThan(br);
  expect(bb, `back ${back}`).toBeGreaterThan(bg);
});

test("The prime tower turns about its corner", async ({ page }) => {
  test.setTimeout(300_000);
  const bytes = edited((config) => {
    config.wipe_tower_rotation_angle = "30";
    config.prime_tower_brim_width = "0";
    config.filament_colour = ["#ff0000", "#0000ff"];
  });
  await openTop(page, bytes);
  const a = (30 * Math.PI) / 180;
  const turn = (u: number, v: number): [number, number, number] => [
    POS[0] + u * Math.cos(a) - v * Math.sin(a),
    POS[1] + u * Math.sin(a) + v * Math.cos(a),
    HEIGHT / 2,
  ];
  // Corner-origin local (3,3): first (red) slab.
  const red = await pixel(page, await project(page, turn(3, 3)));
  // Opposite long side local (3, SIZE-3): second (blue) slab.
  const blue = await pixel(page, await project(page, turn(3, SIZE - 3)));
  // Centre-rotated box only: corner-local coords are (w/2,d/2)+R^-1(w/2,d/2)+(w/2-3,d/2-3) > width.
  const centreOnly = [
    POS[0] + SIZE / 2 + (SIZE / 2 - 3) * Math.cos(a) - (SIZE / 2 - 3) * Math.sin(a),
    POS[1] + SIZE / 2 + (SIZE / 2 - 3) * Math.sin(a) + (SIZE / 2 - 3) * Math.cos(a),
    HEIGHT / 2,
  ];
  const plate = await pixel(page, await project(page, centreOnly));
  const [rr, rg, rb] = rgb(red);
  const [br, bg, bb] = rgb(blue);
  expect(rr, `red ${red}`).toBeGreaterThan(rg);
  expect(rr, `red ${red}`).toBeGreaterThan(rb);
  expect(bb, `blue ${blue}`).toBeGreaterThan(br);
  expect(bb, `blue ${blue}`).toBeGreaterThan(bg);
  expect(plate, `plate ${plate}`).not.toBe(red);
  expect(plate, `plate ${plate}`).not.toBe(blue);
});

test("Switching the prime tower off removes its preview", async ({ page }) => {
  test.setTimeout(300_000);
  const bytes = edited((config) => {
    config.filament_colour = ["#ff0000", "#0000ff"];
  });
  await openTop(page, bytes);
  const front = await project(page, [POS[0] + SIZE / 2, POS[1] + SIZE / 4, HEIGHT / 2]);
  const away = await project(page, [POS[0] + SIZE / 2 + 40, POS[1] + SIZE / 4, HEIGHT / 2]);
  const plate = await pixel(page, away);
  const redHue = async (point: Point) => {
    const [r, g, b] = rgb(await pixel(page, point));
    return r > g && r > b;
  };
  await poll(() => redHue(front)).toBe(true);
  const switcher = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await switcher.boundingBox())!;
  await switcher.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(switcher).toHaveAttribute("aria-valuetext", "Expert settings");
  await page.getByRole("tab", { name: "Multimaterial" }).click();
  const checkbox = page.getByRole("checkbox", { name: "enable_prime_tower", exact: true });
  await checkbox.uncheck();
  await poll(async () => pixel(page, front)).toBe(plate);
  await checkbox.check();
  await poll(() => redHue(front)).toBe(true);
});

const canvasData = async (page: import("@playwright/test").Page) => {
  await expect(viewport(page)).not.toHaveAttribute("data-drawing");
  return viewport(page)
    .locator("canvas")
    .evaluate((canvas: HTMLCanvasElement) => canvas.toDataURL());
};

test("The tower preview follows enable_prime_tower with a chosen preset", async ({ page }) => {
  test.setTimeout(300_000);
  const bytes = edited((config) => {
    config.filament_colour = ["#ff0000", "#0000ff"];
  });
  await openTop(page, bytes);
  await choose(page, "Printer preset", "System presets", "Generic Klipper Printer");
  await page.getByRole("button", { name: "Add one filament" }).click();
  await expect(page.getByRole("button", { name: "Filament 2 preset" })).toBeVisible();
  const tree = page.getByTestId("object-list");
  await tree.getByRole("button", { name: "Toggle parts" }).click();
  const part2 = tree.getByRole("treeitem").filter({ hasText: "Part 2" });
  await part2.getByRole("button", { name: "Edit filament for Part 2" }).click();
  await page
    .getByRole("menu", { name: "Filament for Part 2" })
    .getByRole("menuitemradio", { name: "Filament 2" })
    .click();
  const switcher = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await switcher.boundingBox())!;
  await switcher.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(switcher).toHaveAttribute("aria-valuetext", "Expert settings");
  await page.getByRole("tab", { name: "Multimaterial" }).click();
  const checkbox = page.getByRole("checkbox", { name: "enable_prime_tower", exact: true });
  await settled(page);
  const withTower = await canvasData(page);
  await checkbox.uncheck();
  await poll(() => canvasData(page)).not.toBe(withTower);
  const without = await canvasData(page);
  await checkbox.check();
  await poll(() => canvasData(page)).not.toBe(without);
  await checkbox.uncheck();
  await poll(() => canvasData(page)).toBe(without);
});

test("Each tower pixel blends exactly once like the single original volume", async ({ page }) => {
  test.setTimeout(300_000);
  // Points lie between the 10 mm grid lines (local u, v); grid lines shine through and would shift every channel by 8.
  const bytes = edited((config) => {
    config.filament_colour = ["#ff0000", "#0000ff"];
  });
  await openTop(page, bytes);
  const local = async (u: number, v: number, z: number) =>
    pixel(page, await project(page, [POS[0] + u, POS[1] + v, z]));
  const red = await local(10, 5, HEIGHT);
  const brim = await local(-1.5, 5, 0.2);
  const edge = await local(10, SIZE / 2 - 1, HEIGHT);
  const close = (a: string, b: string) => rgb(a).every((v, i) => Math.abs(v - rgb(b)[i]) <= 2);
  expect(close(brim, red), `brim ${brim} vs red ${red}`).toBe(true);
  expect(close(edge, red), `edge ${edge} vs red ${red}`).toBe(true);
  const turned = edited((config) => {
    config.filament_colour = ["#ff0000", "#0000ff"];
    config.wipe_tower_rotation_angle = "30";
  });
  await openTop(page, turned);
  const a = Math.PI / 6;
  const at = async (u: number, v: number, z: number) =>
    pixel(
      page,
      await project(page, [POS[0] + u * Math.cos(a) - v * Math.sin(a), POS[1] + u * Math.sin(a) + v * Math.cos(a), z]),
    );
  const red30 = await at(10, 3, HEIGHT);
  const brim30 = await at(-1.5, 4, 0.2);
  const edge30 = await at(10, SIZE / 2 - 1, HEIGHT);
  expect(close(brim30, red30), `30 brim ${brim30} vs red ${red30}`).toBe(true);
  expect(close(edge30, red30), `30 edge ${edge30} vs red ${red30}`).toBe(true);
});

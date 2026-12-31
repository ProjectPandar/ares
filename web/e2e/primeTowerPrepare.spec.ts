import { readFileSync } from "node:fs";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import { pixel, type Point } from "./pixels";
import { poll, viewport } from "./measureFixture";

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
  await openApp(page);
  await importAppFixture(page, "tower.3mf", bytes);
  await poll(async () => (await uiProbe(page)).objects.length).toBeGreaterThan(0);
  await page.keyboard.press("ControlOrMeta+1");
  await page.getByRole("button", { name: "Fit to plate" }).click();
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
  });
  await openTop(page, bytes);
  const a = (30 * Math.PI) / 180;
  const half = SIZE / 2;
  const turned = [
    POS[0] + half * Math.cos(a) - half * Math.sin(a),
    POS[1] + half * Math.sin(a) + half * Math.cos(a),
    HEIGHT / 2,
  ];
  const tower = await pixel(page, await project(page, turned));
  const far = await pixel(page, await project(page, [POS[0] + SIZE + 5, POS[1] + SIZE / 2, HEIGHT / 2]));
  expect(tower).not.toBe(far);
});

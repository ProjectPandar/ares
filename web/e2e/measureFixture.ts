import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { shownTab } from "./shownTab";

export const TEMPLATE = fileURLToPath(
  new URL("../../tests/parity/custom-gcode-overview/two-plates.3mf", import.meta.url),
);

export type Vec3 = [number, number, number];

export function meshXml(id: number, vertices: Vec3[], triangles: [number, number, number][]): string {
  const points = vertices.map(([x, y, z]) => `<vertex x="${x}" y="${y}" z="${z}"/>`).join("");
  const faces = triangles.map(([a, b, c]) => `<triangle v1="${a}" v2="${b}" v3="${c}"/>`).join("");
  return `<object id="${id}" type="model"><mesh><vertices>${points}</vertices><triangles>${faces}</triangles></mesh></object>`;
}

/** D-prism: semicircle radius 5 (x >= 0), chord x = 0 from y=-5 to y=5, thickness z -1..1 (probe arc_d). */
export function dPrism(): { vertices: Vec3[]; triangles: [number, number, number][] } {
  const arc: [number, number][] = Array.from({ length: 13 }, (_, i) => {
    const a = ((-90 + (180 * i) / 12) * Math.PI) / 180;
    return [5 * Math.cos(a), 5 * Math.sin(a)];
  });
  const n = arc.length;
  const vertices: Vec3[] = [];
  for (const z of [-1, 1]) for (const [x, y] of arc) vertices.push([x, y, z]);
  const triangles: [number, number, number][] = [];
  const bot = (i: number) => i;
  const top = (i: number) => n + i;
  for (let i = 0; i < n; i++) {
    const j = (i + 1) % n;
    triangles.push([bot(i), bot(j), top(j)], [bot(i), top(j), top(i)]);
  }
  triangles.push([top(0), top(1), top(2)]);
  for (let i = 2; i < n - 1; i++) triangles.push([top(0), top(i), top(i + 1)]);
  triangles.push([bot(0), bot(2), bot(1)]);
  for (let i = 2; i < n - 1; i++) triangles.push([bot(0), bot(i + 1), bot(i)]);
  return { vertices, triangles };
}

/** Cube side 10 centred on the origin (probe cube scaled by 5). */
export function cube(): { vertices: Vec3[]; triangles: [number, number, number][] } {
  const vertices: Vec3[] = [
    [-5, -5, -5],
    [5, -5, -5],
    [5, 5, -5],
    [-5, 5, -5],
    [-5, -5, 5],
    [5, -5, 5],
    [5, 5, 5],
    [-5, 5, 5],
  ];
  const triangles: [number, number, number][] = [
    [4, 5, 6],
    [4, 6, 7],
    [0, 2, 1],
    [0, 3, 2],
    [0, 1, 5],
    [0, 5, 4],
    [3, 7, 6],
    [3, 6, 2],
    [0, 4, 7],
    [0, 7, 3],
    [1, 2, 6],
    [1, 6, 5],
  ];
  return { vertices, triangles };
}

/** The two-plates project with a known D-prism (object 2) and cube (object 3) side by side on plate 1. */
export function templateEntries() {
  return unzipSync(readFileSync(TEMPLATE));
}

export function packEntries(entries: Record<string, Uint8Array>): Buffer {
  return Buffer.from(zipSync(entries));
}

export function fixture(): Buffer {
  const entries = templateEntries();
  const d = dPrism();
  const c = cube();
  const model = `<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
 <resources>${meshXml(2, d.vertices, d.triangles)}${meshXml(3, c.vertices, c.triangles)}</resources>
 <build>
  <item objectid="2" transform="1 0 0 0 1 0 0 0 1 110 110 1" printable="1" auto_drop="1"/>
  <item objectid="3" transform="1 0 0 0 1 0 0 0 1 140 110 5" printable="1" auto_drop="1"/>
 </build>
</model>`;
  entries["3D/3dmodel.model"] = strToU8(model);
  const object3 = `<model_instance>
      <metadata key="object_id" value="3"/>
      <metadata key="instance_id" value="0"/>
      <metadata key="identify_id" value="15"/>
    </model_instance>`;
  let settings = strFromU8(entries["Metadata/model_settings.config"]);
  const plates = settings.split("<plate>");
  if (plates.length !== 3) throw new Error("two-plates fixture plates changed");
  plates[1] = plates[1].replace("</plate>", `${object3}\n  </plate>`);
  plates[2] = plates[2].replace(/<model_instance>[\s\S]*?<\/model_instance>/u, "");
  settings = plates.join("<plate>");
  entries["Metadata/model_settings.config"] = strToU8(settings);
  return Buffer.from(zipSync(entries));
}

export const poll = <T>(fn: () => T | Promise<T>) => expect.poll(fn, { timeout: 30_000 });
export const viewport = (page: Page) => shownTab(page).getByTestId("viewport");
export const panel = (page: Page) => page.getByRole("region", { name: "Measure", exact: true });
export const selection = (page: Page, index: 0 | 1) =>
  panel(page).locator(".measure-selection").nth(index).locator(".measure-selection-value");
export const rows = (page: Page) =>
  panel(page)
    .locator(".measure-table tr")
    .evaluateAll((elements) =>
      Object.fromEntries(
        elements.map((row) => [row.querySelector("th")!.textContent!, row.querySelector("td")!.textContent!] as const),
      ),
    );
export const objects = (page: Page) =>
  page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "cube10.stl" });
export const position = (page: Page, axis: "X" | "Y" | "Z") =>
  page.getByRole("textbox", { name: `Position ${axis}`, exact: true });

export async function settled(page: Page) {
  await expect(viewport(page)).not.toHaveAttribute("data-drawing");
}

// Fit to objects in the Top view frames the union of the D-prism (x 110..115, y 105..115, z 0..2)
// and the cube (x 135..145, y 105..115, z 0..10): centre (127.5, 110, 5), half size (17.5, 5, 5).
export const CENTER: Vec3 = [127.5, 110, 5];
export const BOX_MIN: Vec3 = [110, 105, 0];
export const BOX_MAX: Vec3 = [145, 115, 10];
export const EYE = {
  top: [0, -1e-4, 1] as Vec3,
  bottom: [0, -1e-4, -1] as Vec3,
  plate: [0, -Math.SQRT1_2, Math.SQRT1_2] as Vec3,
  front: [0, -1, 0] as Vec3,
};
export let currentView: keyof typeof EYE = "top";

export const sub = (a: Vec3, b: Vec3): Vec3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
export const mul = (a: Vec3, s: number): Vec3 => [a[0] * s, a[1] * s, a[2] * s];
export const dot = (a: Vec3, b: Vec3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const cross = (a: Vec3, b: Vec3): Vec3 => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
export const norm = (a: Vec3) => Math.hypot(...a);
export const unit = (a: Vec3): Vec3 => mul(a, 1 / norm(a));

export function basis(eye: Vec3, aspect: number, box = { min: BOX_MIN, max: BOX_MAX }) {
  const half = mul(sub(box.max, box.min), 0.5);
  const centre = [box.min[0] + half[0], box.min[1] + half[1], box.min[2] + half[2]] as Vec3;
  const z = unit(eye);
  const right = unit(cross([0, 0, 1], z));
  const up = cross(z, right);
  const forward = mul(z, -1);
  const tanY = Math.tan((35 * Math.PI) / 360);
  const tanX = tanY * aspect;
  let distance = 0;
  for (const x of [box.min[0], box.max[0]]) {
    for (const y of [box.min[1], box.max[1]]) {
      for (const zz of [box.min[2], box.max[2]]) {
        const corner = sub([x, y, zz], centre);
        const depth = dot(corner, forward) * 1.25;
        distance = Math.max(
          distance,
          (Math.abs(dot(corner, right)) * 1.25) / tanX - depth,
          (Math.abs(dot(corner, up)) * 1.25) / tanY - depth,
        );
      }
    }
  }
  return { right, up, forward, tanX, tanY, distance, centre };
}

export async function screenPoint(
  page: Page,
  point: Vec3,
  bounds = { min: BOX_MIN, max: BOX_MAX },
): Promise<[number, number]> {
  await settled(page);
  const canvas = viewport(page).locator("canvas");
  const box = (await canvas.boundingBox())!;
  const orientation = basis(EYE[currentView], box.width / box.height, bounds);
  const camera = { ...orientation, distance: basis(EYE.plate, box.width / box.height, bounds).distance };
  const relative = sub(point, camera.centre);
  // `zoomToBox` places the camera 1000 mm back and scales by its zoom instead of moving the eye.
  const depth = 1000 + dot(relative, camera.forward);
  const zoom = 1000 / camera.distance;
  const ndcX = (dot(relative, camera.right) * zoom) / (depth * camera.tanX);
  const ndcY = (dot(relative, camera.up) * zoom) / (depth * camera.tanY);
  return [box.x + ((ndcX + 1) / 2) * box.width, box.y + ((1 - ndcY) / 2) * box.height];
}

export async function clickWorld(page: Page, point: Vec3) {
  const [x, y] = await screenPoint(page, point);
  await page.mouse.click(x, y);
}

export async function shiftClickWorld(page: Page, point: Vec3) {
  const [x, y] = await screenPoint(page, point);
  await page.mouse.move(x, y);
  await poll(async () => (await panel(page).getAttribute("data-measure-hover")) ?? "").not.toBe("");
  await page.keyboard.down("Shift");
  await poll(async () => (await panel(page).getAttribute("data-measure-point")) ?? "").not.toBe("");
  await page.mouse.down();
  await page.mouse.up();
  await page.keyboard.up("Shift");
}

const VIEWS = {
  Top: ["ControlOrMeta+1", "top"],
  Bottom: ["ControlOrMeta+2", "bottom"],
  "Current plate": ["ControlOrMeta+7", "plate"],
  Front: ["ControlOrMeta+3", "front"],
} as const;

export async function view(page: Page, name: keyof typeof VIEWS) {
  const [keys, eye] = VIEWS[name];
  await page.keyboard.press(keys);
  currentView = eye;
  await settled(page);
}

export async function openMeasure(page: Page) {
  await page.keyboard.press("u");
  await expect(panel(page)).toBeVisible();
}

export async function selectBoth(page: Page) {
  await expect(objects(page)).toHaveCount(2);
  await objects(page).nth(0).click();
  await objects(page)
    .nth(1)
    .click({ modifiers: ["Control"] });
}

export async function fitObjects(page: Page, name: "Top" | "Current plate" = "Top") {
  await page.getByRole("button", { name: "Fit camera to scene or selected object." }).click();
  if (name === "Current plate") currentView = "plate";
  else await view(page, name);
  await settled(page);
}

export async function fitAllObjects(page: Page, name: "Top" | "Current plate" = "Top") {
  await page.keyboard.press("ControlOrMeta+Shift+a");
  await fitObjects(page, name);
  await page.keyboard.press("Escape");
  await settled(page);
}

export const R = 5;
export const CIRCLE_XY: [number, number] = [
  110 + (R - 0.3) * Math.cos((7.5 * Math.PI) / 180),
  110 + (R - 0.3) * Math.sin((7.5 * Math.PI) / 180),
];
export const CIRCLE_POINT: Vec3 = [CIRCLE_XY[0], CIRCLE_XY[1], 0];
export const CIRCLE_TOP: Vec3 = [CIRCLE_XY[0], CIRCLE_XY[1], 2];
export const CENTER_TOP: Vec3 = [110, 110, 2];
export const CENTER_BOTTOM: Vec3 = [110, 110, 0];
export const D_TOP: Vec3 = [112, 110, 2];
export const D_BOTTOM: Vec3 = [112, 110, 0];
export const D_CHORD: Vec3 = [110.3, 110, 0];
export const CUBE_TOP: Vec3 = [140, 110, 10];
export const CUBE_BOTTOM_EDGE: Vec3 = [140, 114.7, 0];
export const CUBE_SIDE_EDGE: Vec3 = [135.1, 110, 10];
export const CUBE_A: Vec3 = [135.3, 105.3, 10];
export const CUBE_B: Vec3 = [135.3, 114.7, 10];

export async function frontView(page: Page) {
  await view(page, "Front");
}

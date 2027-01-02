// Shared helpers for the texture-displacement Standard panel proof: opening the three window-baked
// projects in the page, saving, and comparing the saved archive with the real window's file.
import { readFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { downloadProjectFile } from "./projectDownload";
import { shownTab } from "./shownTab";

export const repositoryRoot = new URL("../../", import.meta.url).pathname;

export const WINDOW_CASES = [
  {
    name: "one-part",
    input: "tests/parity/saved-texture-displacement/window-bake/one-part-input.3mf",
    window: "tests/parity/saved-texture-displacement/window-bake/one-part-window.3mf",
    note: "Model: 5 k triangles",
  },
  {
    name: "two-parts",
    input: "tests/parity/saved-texture-displacement/window-bake/two-parts-input.3mf",
    window: "tests/parity/saved-texture-displacement/window-bake/two-parts-window.3mf",
    note: "Model: 10 k triangles",
  },
  {
    name: "new-mixed-filaments",
    input: "tests/parity/saved-texture-displacement/window-bake/new-mixed-filaments-input.3mf",
    window: "tests/parity/saved-texture-displacement/window-bake/new-mixed-filaments-window.3mf",
    note: "Model: 5 k triangles",
  },
] as const;

export const texturePanel = (page: Page) => page.getByRole("region", { name: "Texture displacement", exact: true });
export const textureGizmo = (page: Page) =>
  page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Texture displacement", exact: true });
export const viewport = (page: Page) => shownTab(page).getByTestId("viewport");

export function archive(path: string): Record<string, Uint8Array> {
  return unzipSync(readFileSync(path));
}

export async function openReady(page: Page, path: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

export async function selectObject(page: Page, text: RegExp | string) {
  const row = page.getByTestId("object-list").locator(".object-row:not(.plate-row)").filter({ hasText: text }).first();
  if (!(await textureGizmo(page).isEnabled())) await row.click();
  await expect(textureGizmo(page)).toBeEnabled({ timeout: 30_000 });
}

export async function addCube(page: Page) {
  const canvas = (await viewport(page).locator("canvas").boundingBox())!;
  await page.mouse.click(canvas.x + canvas.width * 0.25, canvas.y + canvas.height * 0.25, { button: "right" });
  const menu = page.getByRole("menu", { name: "Default menu", exact: true });
  await expect(menu).toBeVisible();
  await menu.getByRole("menuitem", { name: "Add Primitive", exact: true }).click();
  await page
    .getByRole("menu", { name: "Add Primitive", exact: true })
    .getByRole("menuitem", { name: "Cube", exact: true })
    .click();
  const dialog = page.getByRole("dialog", { name: "Cube", exact: true });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("object-list")).toContainText("Cube");
  await selectObject(page, /Cube/);
}

export async function openTextureTool(page: Page, text: RegExp | string) {
  await selectObject(page, text);
  await textureGizmo(page).click();
  await expect(texturePanel(page)).toBeVisible();
}

export async function saveProjectAs(page: Page, path: string) {
  await downloadProjectFile(page, path);
}

export async function bakeAndWait(page: Page, note: string) {
  const panel = texturePanel(page);
  await expect(panel.getByRole("button", { name: "Bake", exact: true })).toBeEnabled({ timeout: 60_000 });
  await panel.getByRole("button", { name: "Bake", exact: true }).click();
  await expect(panel.locator(".texture-note")).toContainText(note, { timeout: 300_000 });
  await expect(panel.getByRole("button", { name: "Stop", exact: true })).toHaveCount(0);
}

function textureMember(files: Record<string, Uint8Array>, extension: ".json" | ".png"): [string, Uint8Array] {
  const name = Object.keys(files).find(
    (candidate) => candidate.startsWith("Metadata/texture_displacement/") && candidate.endsWith(extension),
  );
  expect(name, `texture ${extension} member`).toBeDefined();
  return [name!, files[name!]];
}

/** The saved project equals the window's baked file in mesh, paint, texture JSON/PNG and filament list. */
export function expectWindowBakedEqual(savedPath: string, windowPath: string, caseName: string) {
  const saved = archive(savedPath);
  const window = archive(windowPath);
  for (const name of Object.keys(window).filter(
    (candidate) => candidate.startsWith("3D/Objects/") && candidate.endsWith(".model"),
  )) {
    expect(saved[name], `${caseName}: ${name} exists`).toBeDefined();
    expect(Buffer.compare(Buffer.from(saved[name]), Buffer.from(window[name])), `${caseName}: ${name} bytes`).toBe(0);
  }
  const [savedJsonName, savedJsonBytes] = textureMember(saved, ".json");
  const [windowJsonName, windowJsonBytes] = textureMember(window, ".json");
  const normalize = (name: string, bytes: Uint8Array) => {
    const value = JSON.parse(strFromU8(bytes));
    value.layers[0].path_in_3mf = "<png>";
    expect(name).toMatch(/^Metadata\/texture_displacement\/.+\.json$/);
    return value;
  };
  expect(normalize(savedJsonName, savedJsonBytes), `${caseName}: layers/options`).toEqual(
    normalize(windowJsonName, windowJsonBytes),
  );
  expect(
    Buffer.compare(Buffer.from(textureMember(saved, ".png")[1]), Buffer.from(textureMember(window, ".png")[1])),
    `${caseName}: texture PNG bytes`,
  ).toBe(0);
  const config = (bytes: Uint8Array) => JSON.parse(strFromU8(bytes));
  const savedConfig = config(saved["Metadata/project_settings.config"]);
  const windowConfig = config(window["Metadata/project_settings.config"]);
  for (const key of [
    "filament_colour",
    "filament_multi_colour",
    "filament_colour_type",
    "filament_is_mixed",
    "filament_mixed_components",
    "filament_mixed_gradient",
    "filament_mixed_gradient_curve",
    "filament_mixed_gradient_per_part",
    "filament_mixed_gradient_range",
    "filament_mixed_sublayer_ratios",
  ]) {
    expect(savedConfig[key], `${caseName}: ${key}`).toEqual(windowConfig[key]);
  }
  if (caseName === "new-mixed-filaments") {
    expect(savedConfig.filament_colour).toHaveLength(12);
    expect(savedConfig.filament_is_mixed.filter((value: string) => value === "1")).toHaveLength(8);
  }
}

export function geometry(path: string) {
  const files = archive(path);
  let triangles = 0;
  let minZ = Infinity;
  let maxZ = -Infinity;
  let painted = false;
  for (const [name, bytes] of Object.entries(files)) {
    if (!name.startsWith("3D/Objects/") || !name.endsWith(".model")) continue;
    const text = strFromU8(bytes);
    triangles += (text.match(/<triangle /g) ?? []).length;
    if (text.includes("paint_texture_0=")) painted = true;
    for (const match of text.matchAll(/<vertex x="([^"]+)" y="([^"]+)" z="([^"]+)"/g)) {
      const z = Number(match[3]);
      minZ = Math.min(minZ, z);
      maxZ = Math.max(maxZ, z);
    }
  }
  return { triangles, zExtent: maxZ - minZ, painted, files };
}

export function hasTextureJson(path: string) {
  return Object.keys(archive(path)).some(
    (name) => name.startsWith("Metadata/texture_displacement/") && name.endsWith(".json"),
  );
}

export function modelFilesEqual(a: string, b: string) {
  const left = archive(a);
  const right = archive(b);
  const names = Object.keys(left).filter((name) => name.startsWith("3D/Objects/") && name.endsWith(".model"));
  return (
    names.length ===
      Object.keys(right).filter((name) => name.startsWith("3D/Objects/") && name.endsWith(".model")).length &&
    names.every((name) => right[name] && Buffer.compare(Buffer.from(left[name]), Buffer.from(right[name])) === 0)
  );
}

/** The model meshes of a saved project: vertices and triangles in file order. */
export function modelMeshes(path: string) {
  const files = archive(path);
  const out: { name: string; vertices: number[][]; triangles: number[][] }[] = [];
  for (const [name, bytes] of Object.entries(files)) {
    if (!name.startsWith("3D/Objects/") || !name.endsWith(".model")) continue;
    const text = strFromU8(bytes);
    out.push({
      name,
      vertices: [...text.matchAll(/<vertex x="([^"]+)" y="([^"]+)" z="([^"]+)"/g)].map((m) => [
        Number(m[1]),
        Number(m[2]),
        Number(m[3]),
      ]),
      triangles: [...text.matchAll(/<triangle v1="(\d+)" v2="(\d+)" v3="(\d+)"/g)].map((m) => [
        Number(m[1]),
        Number(m[2]),
        Number(m[3]),
      ]),
    });
  }
  return out;
}

/** The Normal preview probe stored on the viewport element. */
export async function previewProbe(page: Page): Promise<{
  palette: [number, number, number][];
  parts: { volume: number; triangles: number }[];
} | null> {
  const text = await page.locator(".viewport").first().getAttribute("data-texture-preview");
  return text ? (JSON.parse(text) as never) : null;
}

/** The stored texture-displacement paint bitstreams of a saved project's model files. */
export function paintTextureState(path: string): string {
  const files = archive(path);
  const parts: string[] = [];
  for (const [name, bytes] of Object.entries(files)) {
    if (!name.startsWith("3D/Objects/") || !name.endsWith(".model")) continue;
    parts.push(...[...strFromU8(bytes).matchAll(/paint_texture_0="([^"]*)"/g)].map((match) => match[1]!));
  }
  return parts.join("|");
}

/** The saved texture-displacement layers/options JSON of a project. */
export function textureState(path: string): {
  options: { active_slot: number; panel_mode: number } & Record<string, unknown>;
  layers: { slot: number; name: string; depth_mm: number }[] & Record<string, unknown>[];
} {
  const files = archive(path);
  const name = Object.keys(files).find(
    (candidate) => candidate.startsWith("Metadata/texture_displacement/") && candidate.endsWith(".json"),
  )!;
  return JSON.parse(strFromU8(files[name]!));
}

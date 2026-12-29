import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { unzipSync } from "fflate";
import { expect, type Download, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import {
  offPlateExport,
  paintedTwoColourExport,
  pictureMembers,
  pickIds,
  pngPixels,
  pngSize,
} from "./platePictureArchive";

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/file-plate-pictures/", import.meta.url));
const fixture = (path: string) => `${root}${path}`;

function identifyIds(archive: Record<string, Uint8Array>, plate?: number): number[] {
  const text = Buffer.from(archive["Metadata/model_settings.config"]!).toString("utf8");
  if (plate === undefined) return [...text.matchAll(/key="identify_id" value="(\d+)"/g)].map((m) => Number(m[1]));
  const block = [...text.matchAll(/<plate>[\s\S]*?<\/plate>/g)][plate - 1]?.[0] ?? "";
  return [...block.matchAll(/key="identify_id" value="(\d+)"/g)].map((m) => Number(m[1]));
}

async function open(page: Page, path: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("project-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function pickFile(page: Page, item: string): Promise<Download> {
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    (async () => {
      await page.getByRole("button", { name: "File", exact: true }).click();
      const menu = page.getByRole("menu", { name: "File", exact: true });
      if (item === "Save Project") await menu.getByRole("menuitem", { name: "Save Project", exact: true }).click();
      else if (item === "Save Project as…")
        await menu.getByRole("menuitem", { name: "Save Project as…", exact: true }).click();
      else {
        await menu.getByRole("menuitem", { name: "Export", exact: true }).hover();
        await page
          .getByRole("menu", { name: "Export", exact: true })
          .getByRole("menuitem", { name: item, exact: true })
          .click();
      }
    })(),
  ]);
  return download;
}

async function archiveOf(download: Download) {
  return unzipSync(readFileSync((await download.path())!));
}

function expectPictureOrder(archive: Record<string, Uint8Array>, plates: readonly number[]) {
  const names = Object.keys(archive);
  const expected = pictureMembers(plates);
  const positions = expected.map((name) => names.indexOf(name));
  expect(
    positions.every((position) => position >= 0),
    `missing pictures: ${names.join(", ")}`,
  ).toBe(true);
  expect(positions).toEqual([...positions].sort((a, b) => a - b));
  // The content types member precedes the picture group; the rest of the package follows it.
  expect(names[0]).toBe("[Content_Types].xml");
  expect(names.slice(1, 1 + expected.length)).toEqual(expected);
}

function expectPngSizes(archive: Record<string, Uint8Array>, plates: readonly number[]) {
  for (const plate of plates) {
    for (const name of [
      `Metadata/plate_${plate}.png`,
      `Metadata/plate_no_light_${plate}.png`,
      `Metadata/top_${plate}.png`,
      `Metadata/pick_${plate}.png`,
    ])
      expect(pngSize(archive[name]!), name).toEqual([512, 512]);
    expect(pngSize(archive[`Metadata/plate_${plate}_small.png`]!), "small").toEqual([128, 128]);
  }
}

test("Save Project, Generic 3MF and Preview sliced exports carry native plate pictures and pick identify ids", async ({
  page,
}, _info) => {
  test.setTimeout(400_000);
  mkdirSync(artifacts, { recursive: true });
  await open(page, fixture("tests/parity/window-export/one-part.3mf"));
  const results: unknown[] = [];

  const saved = await archiveOf(await pickFile(page, "Save Project as…"));
  expectPictureOrder(saved, [1]);
  expectPngSizes(saved, [1]);
  expect([...pickIds(saved["Metadata/pick_1.png"]!)]).toEqual([6]);
  results.push({ export: "save-project", members: Object.keys(saved) });

  const generic = await archiveOf(await pickFile(page, "Export Generic 3MF..."));
  expectPictureOrder(generic, [1]);
  expectPngSizes(generic, [1]);
  expect([...pickIds(generic["Metadata/pick_1.png"]!)]).toEqual([6]);
  results.push({ export: "generic-3mf", members: Object.keys(generic) });

  await page.keyboard.press("ControlOrMeta+r");
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  await expect(page).toHaveURL(/#\/preview$/);
  const [slicedDownload] = await Promise.all([page.waitForEvent("download"), page.keyboard.press("ControlOrMeta+g")]);
  const sliced = await archiveOf(slicedDownload);
  expectPictureOrder(sliced, [1]);
  expectPngSizes(sliced, [1]);
  expect([...pickIds(sliced["Metadata/pick_1.png"]!)]).toEqual([6]);
  expect(pickIds(sliced["Metadata/pick_1.png"]!).has(6)).toBe(true);
  results.push({ export: "preview-sliced", members: Object.keys(sliced) });
  writeFileSync(`${artifacts}pictures.json`, `${JSON.stringify(results, null, 2)}\n`);
});

test("off-plate objects are missing from every picture and painted colours keep no-light alpha", async ({
  page,
}, info) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  const offPlate = info.outputPath("off-plate.3mf");
  writeFileSync(offPlate, offPlateExport());
  await open(page, offPlate);
  const archive = await archiveOf(await pickFile(page, "Save Project as…"));
  for (const plate of [1, 2]) expectPngSizes(archive, [plate]);
  const plate1 = [...pickIds(archive["Metadata/pick_1.png"]!)].sort((a, b) => a - b);
  const plate2 = [...pickIds(archive["Metadata/pick_2.png"]!)].sort((a, b) => a - b);
  expect(plate1).toEqual(identifyIds(archive, 1));
  expect(plate2).toEqual(identifyIds(archive, 2));

  const paintedFixture = info.outputPath("painted-two-colour.3mf");
  writeFileSync(paintedFixture, paintedTwoColourExport());
  await open(page, paintedFixture);
  const painted = await archiveOf(await pickFile(page, "Save Project as…"));
  expect([...pickIds(painted["Metadata/pick_1.png"]!)].sort((a, b) => a - b)).toEqual(
    identifyIds(painted).sort((a, b) => a - b),
  );
  const noLight = pngPixels(painted["Metadata/plate_no_light_1.png"]!);
  const alphas = new Set<number>();
  for (let at = 3; at < noLight.pixels.length; at += 4) if (noLight.pixels[at] !== 0) alphas.add(noLight.pixels[at]!);
  expect([...alphas].some((alpha) => alpha > 0 && alpha < 255)).toBe(true);
  const primary = pngPixels(painted["Metadata/plate_1.png"]!);
  const colors = new Set<string>();
  for (let at = 0; at < primary.pixels.length; at += 4) {
    if (primary.pixels[at + 3] !== 0)
      colors.add(`${primary.pixels[at]},${primary.pixels[at + 1]},${primary.pixels[at + 2]}`);
  }
  expect(colors.size).toBeGreaterThan(2);
  writeFileSync(
    `${artifacts}off-painted.json`,
    `${JSON.stringify({ plate1, plate2, alphas: [...alphas] }, null, 2)}\n`,
  );
});

test("without WebGL or after context loss exports omit pictures and still download", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  await page.addInitScript(() => {
    const original = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement, type: string, ...args: unknown[]) {
      if (type.startsWith("webgl")) return null;
      return (original as (...values: unknown[]) => RenderingContext | null).call(this, type, ...args);
    } as typeof HTMLCanvasElement.prototype.getContext;
  });
  await open(page, fixture("tests/parity/window-export/one-part.3mf"));
  for (const item of ["Save Project", "Export Generic 3MF..."]) {
    const archive = await archiveOf(await pickFile(page, item));
    for (const name of Object.keys(archive))
      expect(name).not.toMatch(/Metadata\/(?:plate|plate_no_light|top|pick)_1(?:_small)?\.png$/);
  }
});

test("a lost WebGL context omits pictures and still downloads", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  await open(page, fixture("tests/parity/window-export/one-part.3mf"));
  await page.evaluate(() => {
    const canvas = document.querySelector("canvas");
    const gl = (canvas?.getContext("webgl2") ?? canvas?.getContext("webgl")) as WebGL2RenderingContext | null;
    gl?.getExtension("WEBGL_lose_context")?.loseContext();
  });
  const archive = await archiveOf(await pickFile(page, "Save Project"));
  for (const name of Object.keys(archive))
    expect(name).not.toMatch(/Metadata\/(?:plate|plate_no_light|top|pick)_1(?:_small)?\.png$/);
});

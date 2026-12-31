import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { build, preview, type PreviewServer } from "vite";
import { normalize, probeGcode } from "./orcaGcode";
import { test } from "./failureDiagnostics";
import { type PublicScene } from "./planarCutOracle";
import { expectSplitScene, runSplitProbe, splitProbeForLane } from "./platerSplitOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const TWO_SHEETS = "split-flat-two-sheets.3mf";
let sheetsOnBed = "";
const fixturePath = (name: string) =>
  name === TWO_SHEETS ? sheetsOnBed : fileURLToPath(new URL(`../../tests/parity/planar-cut/${name}`, import.meta.url));
const rows = [
  { name: "split-flat-solid-sheet2.3mf", mode: "parts" },
  { name: "split-flat-solid-sheet2.3mf", mode: "objects" },
  { name: "split-flat-solid-sheet4.3mf", mode: "parts" },
  { name: "split-flat-solid-sheet4.3mf", mode: "objects" },
  { name: "split-flat-two-solids-sheet.3mf", mode: "parts" },
  { name: "split-flat-two-solids-sheet.3mf", mode: "objects" },
  { name: TWO_SHEETS, mode: "parts" },
  { name: TWO_SHEETS, mode: "objects" },
] as const;
const lanes = ["official", "seeded"] as const;
type Lane = (typeof lanes)[number];
type Mode = (typeof rows)[number]["mode"];
type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;

let server: PreviewServer;

/**
 * The two sheets on the bed instead of 6 mm above it: a project loses the height of a single floating part when it
 * opens (ModelObject::ensure_on_bed, Model.cpp:1909-1934), which the probe does not do.
 */
function writeSheetsOnBed(directory: string) {
  const entries = unzipSync(readFileSync(new URL(`../../tests/parity/planar-cut/${TWO_SHEETS}`, import.meta.url)));
  const model = "3D/3dmodel.model";
  entries[model] = strToU8(strFromU8(entries[model]).replace('136 6"', '136 0"'));
  mkdirSync(directory, { recursive: true });
  sheetsOnBed = join(directory, TWO_SHEETS);
  writeFileSync(sheetsOnBed, zipSync(entries));
}

test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "plater-split-flat-page");
  writeSheetsOnBed(join(test.info().project.outputDir, "plater-split-flat"));
  await build({
    root,
    logLevel: "warn",
    build: { outDir, emptyOutDir: true, target: "es2022", chunkSizeWarningLimit: 16_000 },
  });
  server = await preview({ root, logLevel: "warn", build: { outDir }, preview: { host: "127.0.0.1", port: 0 } });
});

test.afterAll(async () => server?.close());

test.beforeEach(async ({ page }) => {
  await page.goto(server.resolvedUrls!.local[0]);
  await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
});

const call = <T>(page: Page, method: string, ...args: unknown[]) =>
  page.evaluate(([name, values]) => (window as unknown as { plater: Harness }).plater[name](...values), [
    method,
    args,
  ] as const) as Promise<T>;

async function load(page: Page, name: string) {
  await call(page, "load", [...readFileSync(fixturePath(name))], name);
}

async function applySplit(page: Page, name: string, mode: Mode) {
  if (mode === "parts") {
    await call(page, "splitToParts", 0, 0);
  } else if (name === "split-flat-solid-sheet2.3mf") {
    await expect(call(page, "splitToObjects", 0, false)).rejects.toThrow("The selected object couldn't be split.");
  } else {
    await call(page, "splitToObjects", 0, false);
  }
}

async function split(page: Page, name: string, mode: Mode) {
  await load(page, name);
  await applySplit(page, name, mode);
  return call<PublicScene>(page, "scene");
}

async function expectGcode(
  page: Page,
  name: string,
  mode: Mode,
  target: number,
  slice: { error?: string; path?: string },
) {
  await load(page, name);
  await applySplit(page, name, mode);
  if (mode === "objects") {
    const scene = await call<PublicScene>(page, "scene");
    for (let index = scene.objects.length - 1; index >= 0; index -= 1) {
      if (index !== target) await call(page, "deleteObject", index);
    }
  }
  if (slice.error !== undefined) {
    await expect(call(page, "slice", 1)).rejects.toThrow();
    return;
  }
  const actual = await call<string>(page, "slice", 1);
  const expected = probeGcode(slice.path!);
  expect(normalize(actual, "Ares")).toBe(normalize(expected, "OrcaSlicer"));
}

async function expectRow(page: Page, info: TestInfo, lane: Lane, row: (typeof rows)[number]) {
  const probe = splitProbeForLane(lane);
  test.skip(probe === null, `The ${lane} split probe was not provisioned`);
  const fixture = fixturePath(row.name);
  const { receipt } = runSplitProbe(probe!, lane, row.mode, fixture, info);
  const after = await split(page, row.name, row.mode);
  expectSplitScene(after, receipt.after_split.objects);
  expect(receipt.slices).toHaveLength(after.objects.length);
  if (row.mode === "parts") {
    if (after.objects.length > 0) await expectGcode(page, row.name, row.mode, 0, receipt.slices[0]);
    return;
  }
  for (let index = 0; index < after.objects.length; index += 1) {
    await expectGcode(page, row.name, row.mode, index, receipt.slices[index]);
  }
}

for (const lane of lanes) {
  test(`Flat sheet split rows match the ${lane} Native source probe`, async ({ page }, info) => {
    for (const row of rows) await expectRow(page, info, lane, row);
  });
}

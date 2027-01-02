import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename } from "node:path";
import { fileURLToPath } from "node:url";
import { strFromU8, unzipSync } from "fflate";
import { expect, type Download, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { export3mfProbeForLane, type Generic3mfLane, runExport3mfProbe } from "./fileGeneric3mfOracle";
import { PROJECT_CONFIG } from "./presetSelectOracle";
import { openedSelection } from "./selectedPresetLines";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const orca = process.env.ORCA_SLICER_DIR ?? `${repositoryRoot}OrcaSlicer/`;
const artifacts = fileURLToPath(new URL("../../target/web-e2e/file-generic-3mf-export/", import.meta.url));
const fixture = (path: string) => `${repositoryRoot}${path}`;
const fixtureStem = (path: string) => basename(path).replace(/\.3mf$/i, "");
const lanes: Generic3mfLane[] = ["official", "seeded"];

const cases = [
  "tests/parity/window-export/one-part.3mf",
  "tests/parity/window-export/several-parts.3mf",
  "tests/parity/window-export/nonordinary.3mf",
  "tests/parity/planar-cut/split-disconnected.3mf",
  "tests/parity/window-export/mirrored-instance.3mf",
  "tests/parity/window-export/mirrored-volume.3mf",
  "tests/parity/window-export/rotated.3mf",
  "tests/parity/window-export/scaled.3mf",
  "tests/parity/partial-volume/nonprintable-inside.3mf",
  "tests/parity/planar-cut/align-front-two-objects.3mf",
  "tests/parity/window-export/name-dots.3mf",
  "tests/parity/window-export/name-refused.3mf",
  "tests/parity/window-export/turned-z90.3mf",
  "tests/parity/window-export/turned-z180.3mf",
  "tests/parity/window-export/turned-xz30.3mf",
  "tests/parity/window-export/mirrored-turned.3mf",
  "tests/parity/window-export/sheared-turned.3mf",
  "tests/parity/window-export/above-bed-5.3mf",
  "tests/parity/window-export/above-bed-5-no-autodrop.3mf",
  "tests/parity/window-export/sunk-2-one-part.3mf",
  "tests/parity/window-export/sunk-2-several-parts.3mf",
  "tests/parity/window-export/two-plates.3mf",
  "tests/parity/window-export/two-plates-offplate.3mf",
  "tests/parity/window-export/no-source-file.3mf",
  "tests/parity/window-export/embedded-presets.3mf",
  "tests/parity/window-export/painted-color.3mf",
  "tests/parity/window-export/painted-seam.3mf",
  "tests/parity/window-export/fuzzy-painted.3mf",
  "tests/parity/window-export/painted-supports.3mf",
  "tests/parity/window-export/layer-ranges.3mf",
  "tests/parity/window-export/height-profile.3mf",
  "tests/parity/window-export/brim-ears.3mf",
  "tests/parity/window-export/layer-gcode.3mf",
  "tests/parity/window-export/cut-connectors.3mf",
  "tests/parity/window-export/affine-combined.3mf",
  "tests/parity/window-export/modifier-outside.3mf",
  "tests/parity/window-export/several-instances.3mf",
  "tests/parity/window-export/negative-volume.3mf",
];

/** The Ares compatibility version remains 2.5.0 while the v2.5.5 probe writes its producer version. */
function normalizeVersion(name: string, bytes: Uint8Array): Buffer {
  const text = Buffer.from(bytes).toString("utf8");
  if (name === "3D/3dmodel.model")
    return Buffer.from(
      text.replace('<metadata name="OrcaSlicer">2.5.5</metadata>', '<metadata name="OrcaSlicer">2.5.0</metadata>'),
    );
  if (name === "Metadata/slice_info.config")
    return Buffer.from(
      text.replace('key="OrcaSlicer-Version" value="2.5.5"', 'key="OrcaSlicer-Version" value="2.5.0"'),
    );
  return Buffer.from(bytes);
}

/** The quoted names of the C++ initializer `anchor` opens, without its comments. */
function upstreamList(file: string, anchor: string) {
  const source = readFileSync(`${orca}${file}`, "utf8");
  const start = source.indexOf(anchor);
  if (start < 0) throw new Error(`${file} has no ${anchor}`);
  const rest = source.slice(start + anchor.length);
  const body = rest
    .slice(0, rest.indexOf("};"))
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/\/\/.*$/gm, "");
  return new Set(Array.from(body.matchAll(/"([A-Za-z0-9_]+)"/g), (match) => match[1]));
}

const filamentOptions = upstreamList(
  "src/libslic3r/Preset.cpp",
  "static std::vector<std::string> s_Preset_filament_options {",
);
const variantOptions = upstreamList(
  "src/libslic3r/PrintConfig.cpp",
  "std::set<std::string> filament_options_with_variant = {",
);
const devOptions = upstreamList("src/libslic3r/PrintConfig.cpp", "std::set<std::string> filament_dev_options = {");
const filamentPresetKeys = [...filamentOptions].filter((key) => !variantOptions.has(key) && !devOptions.has(key));

/**
 * The window's `Metadata/project_settings.config` for `path`, from the preset-selection program opening it with
 * the first-run vendor bundles: `full_config_secure` (`PresetBundle.cpp:5769-5781`). `Preset::normalize`
 * (`Preset.cpp:535-579`) sizes a multi-tool printer's non-variant filament options to its nozzle count per preset,
 * and `full_fff_config` (`PresetBundle.cpp:6014-6038`) appends each preset, so the program's one-value-per-filament
 * vector expands to `nozzle_count` copies per filament. The 3MF writer leaves the empty default `plugins` key out.
 */
function expectedConfig(path: string, info: { outputPath: (name: string) => string }) {
  const raw = strFromU8(unzipSync(readFileSync(path))[PROJECT_CONFIG]!);
  const cached = expectedConfigs.get(raw);
  if (cached) {
    const copy = JSON.parse(JSON.stringify(cached.config)) as Record<string, unknown>;
    const from = `(${basename(cached.path)})`;
    const to = `(${basename(path)})`;
    for (const key of ["filament_settings_id", "print_settings_id", "printer_settings_id"]) {
      const value = copy[key];
      copy[key] = Array.isArray(value)
        ? value.map((item) => String(item).replace(from, to))
        : String(value).replace(from, to);
    }
    return copy;
  }
  const selection = openedSelection(path, `${info.outputPath(`preset-${expectedConfigs.size}`)}/`);
  if (!selection) throw new Error("ARES_ORCA_PRESET_SELECT_BIN is required for the Generic 3MF config reference");
  const config = JSON.parse(selection.full_fff_config) as Record<string, unknown>;
  expect(config.plugins, "empty plugins key").toEqual([]);
  delete config.plugins;
  const project = JSON.parse(raw) as {
    single_extruder_multi_material?: string;
    nozzle_diameter?: string[];
    filament_ids?: string[];
  };
  const projectIds = (project.filament_ids ?? []).map(String);
  if (projectIds.some(Boolean)) {
    const count = Array.isArray(config.filament_settings_id) ? config.filament_settings_id.length : projectIds.length;
    config.filament_ids = Array.from({ length: count }, (_, index) => projectIds[index] ?? "");
  }
  const nozzles = project.nozzle_diameter?.length ?? 1;
  if (project.single_extruder_multi_material === "0" && nozzles > 1) {
    for (const key of filamentPresetKeys) {
      const value = config[key];
      if (Array.isArray(value)) config[key] = value.flatMap((item) => Array.from({ length: nozzles }, () => item));
    }
  }
  expectedConfigs.set(raw, { path, config });
  return config;
}

const expectedConfigs = new Map<string, { path: string; config: Record<string, unknown> }>();

const MODEL_SETTINGS = "Metadata/model_settings.config";
const PICTURE_MEMBER = /^Metadata\/(?:plate|plate_no_light|top|pick)_\d+(?:_small)?\.png$/;

function normalizePictureMember(name: string, bytes: Uint8Array): Buffer {
  if (name === "[Content_Types].xml")
    return Buffer.from(
      Buffer.from(bytes)
        .toString("utf8")
        .replace(/^\s*<Default Extension="png"[^>]*\/>\r?\n/m, ""),
    );
  if (name === "_rels/.rels")
    return Buffer.from(
      Buffer.from(bytes)
        .toString("utf8")
        .replace(/^.*Target="\/Metadata\/(?:plate|plate_no_light|top|pick)_\d+(?:_small)?\.png".*\r?\n/gm, ""),
    );
  return Buffer.from(bytes);
}

/** The window numbers the instances anew in every run; the page keeps the file's numbers, which label its G-code. */
const IDENTIFY_ID = /(<metadata key="identify_id" value=")(\d+)/g;
const identifyIds = (bytes: Uint8Array) =>
  [...Buffer.from(bytes).toString("utf8").matchAll(IDENTIFY_ID)].map(([, , id]) => id);

function normalizeModelSettings(bytes: Uint8Array): Buffer {
  const text = Buffer.from(bytes)
    .toString("utf8")
    .replace(/^\s*<metadata key="(?:thumbnail_file|thumbnail_no_light_file|top_file|pick_file)"[^>]*\/>\r?\n/gm, "")
    .replace(IDENTIFY_ID, "$1");
  const start = text.indexOf("  <object ");
  const end = text.indexOf("  <plate>");
  if (start < 0 || end < 0) return Buffer.from(text);
  const blocks = text.slice(start, end).match(/  <object id="[^"]+"[\s\S]*?  <\/object>\n/g);
  if (!blocks || blocks.length < 2) return Buffer.from(text);
  const sorted = [...blocks].sort((left, right) => {
    const id = (block: string) => Number(/id="(\d+)"/.exec(block)![1]);
    return id(left) - id(right);
  });
  return Buffer.from(text.slice(0, start) + sorted.join("") + text.slice(end));
}

async function load(page: Page, path: string) {
  await page.getByTestId("project-input").setInputFiles(fixture(path));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 60_000,
  });
}

async function pickGeneric(page: Page): Promise<Download> {
  const file = page.getByRole("button", { name: "File", exact: true });
  const menu = page.getByRole("menu", { name: "File", exact: true });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    (async () => {
      await file.click();
      await menu.getByRole("menuitem", { name: "Export", exact: true }).hover();
      await page
        .getByRole("menu", { name: "Export", exact: true })
        .getByRole("menuitem", { name: "Export Generic 3MF...", exact: true })
        .click();
    })(),
  ]);
  return download;
}

for (const lane of lanes) {
  test(`Generic 3MF File menu export matches the ${lane} Native probe`, async ({ page }, info) => {
    test.setTimeout(300_000);
    const probe = export3mfProbeForLane(lane);
    test.skip(probe === null, `The ${lane} export-3MF probe was not provisioned`);
    mkdirSync(artifacts, { recursive: true });
    await page.goto("/");
    await expect(page.locator(".engine-dot.ready")).toBeVisible({
      timeout: 60_000,
    });
    const results: unknown[] = [];
    for (const path of cases) {
      await load(page, path);
      const expected = runExport3mfProbe(probe!, lane, fixture(path), info);
      const expectedProject = expectedConfig(fixture(path), info);
      const download = await pickGeneric(page);
      expect(download.suggestedFilename()).toBe(`${fixtureStem(path)}.3mf`);
      const actual = readFileSync((await download.path())!);
      const unpacked = unzipSync(actual);
      const order = Object.keys(unpacked).filter((name) => !PICTURE_MEMBER.test(name));
      const expectedOrder = expected.order.filter((name) => !PICTURE_MEMBER.test(name));
      expect(order, `${path} member order`).toEqual(expectedOrder);
      expect(order, `${path} member names`).toEqual(
        [...expected.members.keys()].filter((name) => !PICTURE_MEMBER.test(name)),
      );
      for (const name of order) {
        const actualBytes = Buffer.from(unpacked[name]);
        if (name === PROJECT_CONFIG) {
          const sorted = Object.fromEntries(
            Object.entries(expectedProject).sort(([left], [right]) => (left < right ? -1 : left > right ? 1 : 0)),
          );
          expect(actualBytes.toString("utf8"), `${path} ${name}`).toBe(`${JSON.stringify(sorted, null, "\t")}\n`);
          continue;
        }
        const expectedBytes = Buffer.from(expected.members.get(name)!);
        const same =
          name === MODEL_SETTINGS
            ? normalizeModelSettings(actualBytes).equals(normalizeModelSettings(expectedBytes))
            : normalizePictureMember(name, normalizeVersion(name, actualBytes)).equals(
                normalizePictureMember(name, normalizeVersion(name, expectedBytes)),
              );
        expect(same, `${path} ${name} bytes`).toBe(true);
      }
      const stored = unzipSync(readFileSync(fixture(path)))[MODEL_SETTINGS];
      const storedIds = identifyIds(stored);
      const exportedIds = identifyIds(unpacked[MODEL_SETTINGS]);
      // The page keeps unique file numbers and gives repeated labels fresh ones (`PlaterSession`).
      expect(new Set(exportedIds).size, `${path} instance numbers are distinct`).toBe(exportedIds.length);
      expect(storedIds, `${path} instance numbers`).toEqual(
        expect.arrayContaining(exportedIds.filter((id) => storedIds.includes(id))),
      );
      if (new Set(storedIds).size === storedIds.length) {
        expect(storedIds, `${path} unique instance numbers stay`).toEqual(expect.arrayContaining(exportedIds));
      }
      results.push({ fixture: path, members: order, bytes: actual.length });
    }
    writeFileSync(`${artifacts}generic-${lane}.json`, `${JSON.stringify(results, null, 2)}\n`);
  });
}

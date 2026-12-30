import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { downloadProjectFile } from "./projectDownload";
import { nativeSelection, presetSelectProbe } from "./presetSelectOracle";
import { projectConfig, saveProjectFixture } from "./saveProjectFixture";
import {
  comparedMembers,
  downloadProject,
  geometry,
  installPrinters,
  nativeExport,
  openProject,
} from "./saveProjectSupport";

const root = fileURLToPath(new URL("../../", import.meta.url));
const object = (page: Page) =>
  page
    .getByTestId("object-list")
    .getByRole("treeitem", { name: /Bracket/ })
    .filter({ hasNotText: "Bracket plate" });
const field = (page: Page, name: string) => page.getByRole("textbox", { name, exact: true });
const commit = async (page: Page, name: string, value: string) => {
  await field(page, name).fill(value);
  await field(page, name).press("Enter");
};
const selectQuality = (page: Page) =>
  page.getByTestId("process-settings").getByRole("tab", { name: "Quality", exact: true }).click();

test("Save Project downloads edited objects, plate assignments and settings that reopen", async ({
  page,
  context,
}, info) => {
  // The headless executable checks compatibility against system presets; the GUI
  // also accepts project-local presets when this vendor is missing.
  await installPrinters(page);
  const opened = info.outputPath("opened", "Brackets.3mf");
  mkdirSync(resolve(opened, ".."), { recursive: true });
  const probe = presetSelectProbe();
  let expectedConfig: string | undefined;
  if (probe) {
    const template = info.outputPath("template", "Brackets.3mf");
    mkdirSync(resolve(template, ".."), { recursive: true });
    writeFileSync(template, saveProjectFixture());
    const { full_fff_config: config } = nativeSelection(probe, `${info.outputPath("native-unedited")}/`, template, [
      "BBL",
    ]);
    writeFileSync(opened, saveProjectFixture({ config }));
    expectedConfig = nativeSelection(probe, `${info.outputPath("native-edited")}/`, opened, ["BBL"], {
      process_edit: { layer_height: "0.27" },
    }).full_fff_config;
  } else {
    writeFileSync(opened, saveProjectFixture());
  }
  await openProject(page, opened);
  await object(page).click();
  await commit(page, "Position X", "145.5");
  await expect(field(page, "Position X")).toHaveValue("145.50");
  await commit(page, "Rotate (absolute) Z", "60");
  await expect(field(page, "Rotate (absolute) Z")).toHaveValue("60.00");
  await selectQuality(page);
  await commit(page, "layer_height", "0.27");
  await expect(field(page, "layer_height")).toHaveValue("0.27");
  const before = await geometry(page);
  expect(before.objects.map(({ name, instances }) => [name, instances.length])).toEqual([
    ["Bracket", 1],
    ["Shim", 2],
  ]);
  expect(before.plates).toEqual([
    [[0, 0]],
    [
      [1, 0],
      [1, 1],
    ],
  ]);

  const downloaded = info.outputPath("Brackets.3mf");
  await downloadProject(page, "Save Project", downloaded);
  const repeat = info.outputPath("save.3mf");
  await downloadProjectFile(page, repeat);
  expect(comparedMembers(repeat)).toEqual(comparedMembers(downloaded));

  const archive = unzipSync(readFileSync(downloaded));
  const saved = JSON.parse(strFromU8(archive[projectConfig]));
  expect(saved.layer_height).toBe("0.27");
  if (expectedConfig !== undefined) {
    const expected = JSON.parse(expectedConfig);
    for (const key of ["filament_colour_type", "flush_volumes_matrix", "flush_volumes_vector"]) {
      expect(expected[key], `Native ${key}`).toBeDefined();
      expect(saved[key], `saved ${key}`).toEqual(expected[key]);
    }
  }
  expect(strFromU8(archive["Metadata/model_settings.config"])).not.toContain('key="gcode_file"');
  expect(Object.keys(archive).filter((name) => /\.gcode(?:\.md5)?$/.test(name))).toEqual([]);

  const fresh = await context.newPage();
  await openProject(fresh, downloaded);
  const after = await geometry(fresh);
  expect(after.plates).toEqual(before.plates);
  expect(after.objects.map(({ name, instances }) => [name, instances.length])).toEqual([
    ["Bracket", 1],
    ["Shim", 2],
  ]);
  for (const [at, model] of after.objects.entries()) {
    for (const [index, item] of model.instances.entries()) {
      const expected = before.objects[at].instances[index];
      expect(item.printable).toBe(expected.printable);
      item.matrix.forEach((value, i) => expect(value).toBeCloseTo(expected.matrix[i], 9));
    }
  }
  await selectQuality(fresh);
  await expect(field(fresh, "layer_height")).toHaveValue("0.27");
  await fresh.close();

  if (expectedConfig === undefined) return;
  const reference = info.outputPath("reference", "Brackets.3mf");
  mkdirSync(resolve(reference, ".."), { recursive: true });
  writeFileSync(reference, saveProjectFixture({ config: expectedConfig, edited: true }));
  for (const leg of ["official", "seeded"] as const) {
    const fromWeb = info.outputPath(leg, "download", "exported.3mf");
    const fromReference = info.outputPath(leg, "reference", "exported.3mf");
    if (!nativeExport(downloaded, fromWeb, leg)) continue;
    nativeExport(reference, fromReference, leg);
    expect(comparedMembers(fromWeb, true), `${leg} OrcaSlicer re-export`).toEqual(comparedMembers(fromReference, true));
  }
});

for (const staleTables of [true, false]) {
  const behavior = staleTables
    ? "opening a one-filament project shrinks old purge tables and supplies the colour type"
    : "opening a project retains a matching purge matrix and its supplied colour type";
  test(behavior, async ({ page }, info) => {
    const probe = presetSelectProbe();
    test.skip(probe === null, "Requires the OrcaSlicer preset-select probe");
    const fixture = (config?: string) => saveProjectFixture({ config, singleObject: true });
    const input = JSON.parse(strFromU8(unzipSync(fixture())[projectConfig])) as Record<string, string | string[]>;
    expect(input.filament_colour).toHaveLength(1);
    input.flush_volumes_vector = ["94", "127", "140", "140", "152", "178", "194", "147"];
    input.flush_volumes_matrix = staleTables
      ? ["0", "181", "213", "221", "190", "0", "227", "240", "248", "252", "0", "273", "279", "283", "291", "0"]
      : ["0"];
    input.flush_multiplier = ["0.57"];
    if (staleTables) delete input.filament_colour_type;
    else input.filament_colour_type = ["0"];
    const opened = info.outputPath("opened", "Brackets.3mf");
    mkdirSync(resolve(opened, ".."), { recursive: true });
    writeFileSync(opened, fixture(JSON.stringify(input)));

    const { full_fff_config: config } = nativeSelection(probe!, `${info.outputPath("native-opened")}/`, opened, [
      "BBL",
    ]);
    const expected = JSON.parse(config) as Record<string, string | string[]>;
    expect(expected.filament_colour_type).toEqual([staleTables ? "1" : "0"]);
    expect(expected.flush_volumes_matrix).toHaveLength(1);
    expect(expected.flush_volumes_vector).toHaveLength(staleTables ? 2 : 8);
    await installPrinters(page);
    await openProject(page, opened);
    const downloaded = info.outputPath("saved", "Brackets.3mf");
    await downloadProjectFile(page, downloaded);
    const saved = JSON.parse(strFromU8(unzipSync(readFileSync(downloaded))[projectConfig])) as typeof expected;

    const reference = info.outputPath("reference", "Brackets.3mf");
    mkdirSync(resolve(reference, ".."), { recursive: true });
    writeFileSync(reference, fixture(config));
    for (const key of ["filament_colour_type", "flush_volumes_matrix", "flush_volumes_vector", "flush_multiplier"]) {
      expect(expected[key], `Native ${key}`).toBeDefined();
      expect.soft(saved[key], `saved ${key}`).toEqual(expected[key]);
    }
    for (const leg of ["official", "seeded"] as const) {
      const fromWeb = info.outputPath(leg, "download", "exported.3mf");
      const fromReference = info.outputPath(leg, "reference", "exported.3mf");
      if (!nativeExport(downloaded, fromWeb, leg)) continue;
      nativeExport(reference, fromReference, leg);
      expect
        .soft(comparedMembers(fromWeb, true), `${leg} OrcaSlicer re-export`)
        .toEqual(comparedMembers(fromReference, true));
    }
  });
}

// Opening a project sizes its filament maps to the filament count (Plater.cpp:8911-8926), and Save Project writes
// them (Plater.cpp:20493). See docs/architecture/2026-12-10-loaded-project-filament-maps.md.
/**
 * Opens `tests/parity/<directory>/<name>` with the Bambu Lab printers installed and saves it. Every member of the
 * Native re-export, in both lanes, must equal that of the GUI's save: the archive with its project config replaced by
 * the GUI probe's opened `full_fff_config`, which Save Project writes (Plater.cpp:20493). `basis` checks the stored
 * and GUI configs first.
 */
async function expectGuiSave(
  page: Page,
  info: TestInfo,
  [directory, name]: [string, string],
  basis: (stored: Record<string, unknown>, gui: Record<string, unknown>) => void,
) {
  const probe = presetSelectProbe();
  test.skip(probe === null, "Requires the OrcaSlicer preset-select probe");
  const opened = info.outputPath("opened", name);
  mkdirSync(resolve(opened, ".."), { recursive: true });
  copyFileSync(join(root, "tests", "parity", directory, name), opened);
  const stored = JSON.parse(strFromU8(unzipSync(readFileSync(opened))[projectConfig])) as Record<string, unknown>;
  const { full_fff_config: config } = nativeSelection(probe!, `${info.outputPath("native-opened")}/`, opened, ["BBL"]);
  basis(stored, JSON.parse(config) as Record<string, unknown>);
  await installPrinters(page, "All Bambu Lab models");
  await openProject(page, opened);
  const downloaded = info.outputPath("saved", name);
  await downloadProjectFile(page, downloaded);

  const reference = info.outputPath("reference", name);
  mkdirSync(resolve(reference, ".."), { recursive: true });
  const archive = unzipSync(readFileSync(opened));
  archive[projectConfig] = strToU8(config);
  writeFileSync(reference, zipSync(archive));
  for (const leg of ["official", "seeded"] as const) {
    const fromWeb = info.outputPath(leg, "download", "exported.3mf");
    const fromReference = info.outputPath(leg, "reference", "exported.3mf");
    if (!nativeExport(downloaded, fromWeb, leg)) continue;
    nativeExport(reference, fromReference, leg);
    expect(comparedMembers(fromWeb, true), `${leg} OrcaSlicer re-export`).toEqual(comparedMembers(fromReference, true));
  }
}

test("Save Project writes the filament maps an opened project resized to its filament count", async ({
  page,
}, info) => {
  const maps = (config: Record<string, unknown>) =>
    ["filament_map", "filament_nozzle_map", "filament_volume_map"].map((key) => config[key]);
  await expectGuiSave(page, info, ["non-tower-retraction", "h2d-stock.3mf"], (stored, gui) => {
    expect(maps(stored), "the stored maps are shorter than the two filaments").toEqual([["1", "2"], ["1"], ["0"]]);
    expect(maps(gui), "the GUI's opened maps").toEqual([
      ["1", "2"],
      ["1", "0"],
      ["0", "0"],
    ]);
  });
});

test("Save Project writes the defaults of stored keys that no preset or project option loads", async ({
  page,
}, info) => {
  await expectGuiSave(
    page,
    info,
    ["filament-group-flush-mechanisms", "h2c_auto_flush_h2c_two_defined_xy.3mf"],
    (stored, gui) => {
      expect(stored.filament_map_2, "the stored engine-derived map").toEqual(["1", "1"]);
      expect(gui.filament_map_2, "the GUI's default").toEqual(["1"]);
    },
  );
});

test("Save Project keeps the model metadata of the project it opened", async ({ page }, info) => {
  await expectGuiSave(page, info, ["master-extruder-id", "stock-right-only.3mf"], () => {
    const archive = unzipSync(
      readFileSync(join(root, "tests", "parity", "master-extruder-id", "stock-right-only.3mf")),
    );
    expect(strFromU8(archive["3D/3dmodel.model"]), "the file was saved by 2.4.2").toContain(
      '<metadata name="OrcaSlicer">2.4.2</metadata>',
    );
    const relationships = strFromU8(archive["_rels/.rels"]);
    for (const cover of ["cover-thumbnail-middle", "cover-thumbnail-small"])
      expect(relationships, `the file names its ${cover}`).toContain(cover);
  });
});

import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { browserGcodeForHeadlessComparison } from "./browserHeadlessGcode";
import { normalize } from "./orcaGcode";
import { platerExport, withoutCliGroups } from "./platerExport";
import { orcaPlateReference, probedTowers, runOrcaPlate, withGuiConfig } from "./platerOracle";
import { exportGcode } from "./presetSliceHelpers";
import { nativeSelection, presetSelectProbe, PROJECT_CONFIG } from "./presetSelectOracle";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const TOWER_FIXTURE = `${repositoryRoot}tests/parity/acceleration-jerk-variants/endpoint-contact.3mf`;
const REFERENCE = process.env.ARES_PARITY_LANE === "seeded" ? "seeded" : "official";
const PLATE = 1;

const combo = (page: Page, name: string) => page.getByRole("button", { name, exact: true });

function differingLines(native: string, browser: string) {
  const [left, right] = [native.split("\n"), browser.split("\n")];
  const cut = (line: string | undefined) => (line === undefined ? "(end)" : line.slice(0, 100));
  const found: string[] = [];
  for (let index = 0; index < Math.max(left.length, right.length) && found.length < 3; index += 1)
    if (left[index] !== right[index])
      found.push(`${index + 1} native ${cut(left[index])} / browser ${cut(right[index])}`);
  return found;
}

/** The tower fixture with rotation 0 and the process column keeping it, so the plater fit clamps y only. */
function towerFixture(directory: string) {
  const fixture = `${directory}tower.3mf`;
  const entries = unzipSync(readFileSync(TOWER_FIXTURE));
  const config = JSON.parse(strFromU8(entries[PROJECT_CONFIG])) as Record<string, unknown>;
  config.wipe_tower_rotation_angle = "0";
  const columns = config.different_settings_to_system as string[];
  columns[0] = "wipe_tower_rotation_angle";
  entries[PROJECT_CONFIG] = strToU8(JSON.stringify(config));
  writeFileSync(fixture, zipSync(entries));
  return fixture;
}

async function installVendor(page: Page, label: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await combo(page, "Printer preset").click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: label, exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
}

async function expectSessionSliceMatchesPlater(
  page: Page,
  info: { outputPath: (name: string) => string },
  fixture: string,
  vendor: string,
) {
  const probe = presetSelectProbe();
  const oracle = orcaPlateReference(REFERENCE);
  if (!probe || !oracle) return;
  test.setTimeout(900_000);
  const directory = `${info.outputPath("")}/`;
  mkdirSync(directory, { recursive: true });
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  const selection = nativeSelection(probe, `${directory}selection/`, fixture, [vendor]);
  const exported = platerExport(selection, fixture, `${directory}plater.3mf`);
  const work = `${mkdtempSync(`${tmpdir()}/ares-web-session-`)}/`;
  runOrcaPlate(exported, PLATE, REFERENCE, work);
  const nativeGcode = readFileSync(`${work}plate_${PLATE}.gcode`, "utf8");
  const native = withGuiConfig(
    withoutCliGroups(normalize(nativeGcode, "OrcaSlicer"), selection),
    selection,
    exported,
    REFERENCE,
  );
  writeFileSync(`${directory}native.gcode`, native);

  await installVendor(page, vendor === "BBL" ? "All Bambu Lab models" : `All ${vendor} models`);
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 300_000 });
  const web = await browserGcodeForHeadlessComparison(
    page,
    normalize(readFileSync(await exportGcode(page, directory), "utf8"), "Ares"),
    native,
  );
  writeFileSync(`${directory}browser.gcode`, web);
  expect(differingLines(native, web), "browser equals the original plater slice").toEqual([]);
  expect(errors).toEqual([]);
}

async function installBambuLab(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({
    timeout: 30_000,
  });
  await combo(page, "Printer preset").click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
}

test("opening a project whose stored prime tower no longer fits reloads the fitted tower into the scene and slice", async ({
  page,
}, info) => {
  const probe = presetSelectProbe();
  const oracle = orcaPlateReference(REFERENCE);
  if (!probe || !oracle) test.skip();
  test.setTimeout(900_000);
  const directory = `${info.outputPath("")}/`;
  mkdirSync(directory, { recursive: true });
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  const fixture = towerFixture(directory);
  const selection = nativeSelection(probe!, `${directory}selection/`, fixture, ["Snapmaker"]);

  await installVendor(page, "All Snapmaker models");
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 60_000,
  });
  const notice = page.getByTestId("wipe-tower-notice");
  await expect(notice).toHaveCount(1);
  await expect(notice).toHaveAttribute("data-level", "regular");
  await expect(notice).toContainText(
    "The prime tower on plate 1 no longer fits where it was placed, so it was moved to free space on the plate.",
  );
  const towers = await probedTowers(page);
  const exported = platerExport(selection, fixture, `${directory}plater.3mf`);
  const entries = unzipSync(readFileSync(exported));
  const config = JSON.parse(strFromU8(entries[PROJECT_CONFIG])) as Record<string, unknown>;
  config.wipe_tower_x = towers[0].map((value) => String(value));
  config.wipe_tower_y = towers[1].map((value) => String(value));
  entries[PROJECT_CONFIG] = strToU8(JSON.stringify(config));
  writeFileSync(exported, zipSync(entries));
  const work = `${mkdtempSync(`${tmpdir()}/ares-web-session-tower-`)}/`;
  runOrcaPlate(exported, PLATE, REFERENCE, work);
  const nativeGcode = readFileSync(`${work}plate_${PLATE}.gcode`, "utf8");
  const native = withGuiConfig(
    withoutCliGroups(normalize(nativeGcode, "OrcaSlicer"), selection),
    selection,
    exported,
    REFERENCE,
  );
  writeFileSync(`${directory}native.gcode`, native);

  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", {
    timeout: 300_000,
  });
  const web = await browserGcodeForHeadlessComparison(
    page,
    normalize(readFileSync(await exportGcode(page, directory), "utf8"), "Ares"),
    native,
  );
  writeFileSync(`${directory}browser.gcode`, web);
  expect(differingLines(native, web), "browser equals the original plater slice").toEqual([]);
  expect(errors).toEqual([]);
});

const SELF_INDEX_FIXTURE = `${repositoryRoot}tests/parity/nozzle-reader-clearance/mixed.3mf`;

test("a malformed filament self-index table refuses at open like OrcaSlicer without trapping", async ({
  page,
}, info) => {
  const probe = presetSelectProbe();
  if (!probe) test.skip();
  test.setTimeout(300_000);
  const directory = `${info.outputPath("")}/`;
  mkdirSync(directory, { recursive: true });
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  expect(() => nativeSelection(probe!, `${directory}selection/`, SELF_INDEX_FIXTURE, ["BBL"])).toThrow(
    /vector::_M_fill_append/,
  );
  await installBambuLab(page);
  await page.getByTestId("import-input").setInputFiles(SELF_INDEX_FIXTURE);
  await expect(page.getByTestId("status")).toContainText(
    "Import failed: invalid configuration file: filament_self_index does not order filament_extruder_variant entries",
    { timeout: 60_000 },
  );
  expect(errors).toEqual([]);
});

const FLOAT_HEADER_FIXTURE = `${repositoryRoot}tests/parity/config-float-header/class.3mf`;

test("a Creality project with non-full float keys refreshes and slices like the original plater", async ({
  page,
}, info) => {
  if (!presetSelectProbe() || !orcaPlateReference(REFERENCE)) test.skip();
  await expectSessionSliceMatchesPlater(page, info, FLOAT_HEADER_FIXTURE, "Creality");
});

const BELT_VOLUME_FIXTURE = `${repositoryRoot}tests/parity/belt-placement/ir3-v2-grid-blocker-two-slots.3mf`;

test("a belt project with multi-volume objects slices through the session route", async ({ page }, info) => {
  if (!presetSelectProbe() || !orcaPlateReference(REFERENCE)) test.skip();
  await expectSessionSliceMatchesPlater(page, info, BELT_VOLUME_FIXTURE, "IdeaFormer");
});

const CROSSHATCH_FIXTURE = `${repositoryRoot}tests/parity/m400-priority/g4-dual-control.3mf`;
const ARC_FIXTURE = `${repositoryRoot}tests/parity/timelapse-object-exclusions/h2c-snapshot.3mf`;

test("a crosshatch project produces the original plater's bytes", async ({ page }, info) => {
  if (!presetSelectProbe() || !orcaPlateReference(REFERENCE)) test.skip();
  await expectSessionSliceMatchesPlater(page, info, CROSSHATCH_FIXTURE, "Creality");
});

test("an arc-fitting project produces the original plater's bytes", async ({ page }, info) => {
  if (!presetSelectProbe() || !orcaPlateReference(REFERENCE)) test.skip();
  await expectSessionSliceMatchesPlater(page, info, ARC_FIXTURE, "BBL");
});

const SAVED_WITHOUT_BODY_FIXTURE = `${repositoryRoot}tests/parity/cli-saved-unsliced-overrides/saved.3mf`;

test("a saved project whose prime tower has no body slices with the GUI's retained G-code", async ({ page }, info) => {
  test.setTimeout(300_000);
  const directory = `${info.outputPath("")}/`;
  mkdirSync(directory, { recursive: true });
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await installVendor(page, "All Creality models");
  await page.getByTestId("import-input").setInputFiles(SAVED_WITHOUT_BODY_FIXTURE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 60_000,
  });
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", {
    timeout: 300_000,
  });
  await expect(page.getByTestId("slice-check-notice")).toContainText("A G-code path goes beyond plate boundaries.");
  const exportButton = page.getByRole("navigation").getByRole("button", {
    name: "Export G-code file",
    exact: true,
  });
  await expect(exportButton).toBeEnabled();
  const [download] = await Promise.all([page.waitForEvent("download"), exportButton.click()]);
  expect(download.suggestedFilename()).toMatch(/^saved_[A-Z]+_.*\.gcode$/);
  await page.getByRole("button", { name: "Output options" }).click();
  await page.getByRole("menuitemradio", { name: "Print plate" }).click();
  await expect(page.getByRole("navigation").getByRole("button", { name: "Print plate", exact: true })).toBeDisabled();
  expect(errors).toEqual([]);
});

function classFixture(
  directory: string,
  name: string,
  edit: (config: Record<string, unknown>, entries: Record<string, Uint8Array>) => void,
) {
  const path = `${directory}${name}.3mf`;
  const entries = unzipSync(readFileSync(FLOAT_HEADER_FIXTURE));
  const config = JSON.parse(strFromU8(entries[PROJECT_CONFIG])) as Record<string, unknown>;
  edit(config, entries);
  entries[PROJECT_CONFIG] = strToU8(JSON.stringify(config));
  writeFileSync(path, zipSync(entries));
  return path;
}

test("a single-nozzle skirt just past the bed warns without failing the slice", async ({ page }, info) => {
  const directory = `${info.outputPath("")}/`;
  mkdirSync(directory, { recursive: true });
  const fixture = classFixture(directory, "skirt-outside", (_config, entries) => {
    const model = strFromU8(entries["3D/3dmodel.model"]);
    entries["3D/3dmodel.model"] = strToU8(model.replace("1 0 0 0 1 0 0 0 1 110 116 5", "1 0 0 0 1 0 0 0 1 6 6 5"));
  });
  await installVendor(page, "All Creality models");
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 60_000,
  });
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", {
    timeout: 300_000,
  });
  await expect(page.getByTestId("slice-check-notice")).toContainText("A G-code path goes beyond plate boundaries.");
});

test("a last layer just past the max print height shows the original height warning", async ({ page }, info) => {
  const directory = `${info.outputPath("")}/`;
  mkdirSync(directory, { recursive: true });
  const fixture = classFixture(directory, "over-height", (config) => {
    config.printable_height = "9.99995";
    const columns = config.different_settings_to_system as string[];
    columns[3] = "printable_height";
  });
  await installVendor(page, "All Creality models");
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 60_000,
  });
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", {
    timeout: 300_000,
  });
  await expect(page.getByTestId("slice-check-notice")).toContainText("A G-code path goes beyond the max print height.");
});

test("a first-layer filament without bed temperature warns and disables printing", async ({ page }, info) => {
  const directory = `${info.outputPath("")}/`;
  mkdirSync(directory, { recursive: true });
  const fixture = classFixture(directory, "unprintable-first-layer", (config, entries) => {
    // Without a plate box the Ender-3 prints on its default plate, the High Temp Plate (Preset.cpp:1142-1154).
    config.hot_plate_temp_initial_layer = ["0", "60"];
    const columns = config.different_settings_to_system as string[];
    columns[1] = "hot_plate_temp_initial_layer";
    columns[2] = "hot_plate_temp_initial_layer";
    const modelSettings = strFromU8(entries["Metadata/model_settings.config"]);
    entries["Metadata/model_settings.config"] = strToU8(
      modelSettings.replace('<metadata key="extruder" value="2"/>', '<metadata key="extruder" value="1"/>'),
    );
  });
  await installVendor(page, "All Creality models");
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 60_000,
  });
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", {
    timeout: 300_000,
  });
  await expect(page.getByTestId("slice-check-notice")).toContainText(
    "Filament 1  cannot be printed directly on the surface of this plate.",
  );
  await page.getByRole("button", { name: "Output options" }).click();
  await page.getByRole("menuitemradio", { name: "Print plate" }).click();
  await expect(page.getByRole("navigation").getByRole("button", { name: "Print plate", exact: true })).toBeDisabled();
});

const MANY_SLOTS_FIXTURE = `${repositoryRoot}tests/parity/belt-placement/ir3-v2-multipart-64-slots-slot1.3mf`;

test("a 64-slot belt project opens and slices on the session route", async ({ page }) => {
  test.setTimeout(900_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await installVendor(page, "All IdeaFormer models");
  await page.getByTestId("import-input").setInputFiles(MANY_SLOTS_FIXTURE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 60_000,
  });
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", {
    timeout: 300_000,
  });
  expect(errors).toEqual([]);
});

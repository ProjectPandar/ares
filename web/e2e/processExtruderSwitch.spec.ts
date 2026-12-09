import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { normalize } from "./orcaGcode";
import { orcaPlate, withGuiConfig } from "./platerOracle";
import { platerExport, withoutCliGroups } from "./platerExport";
import { nativeSelection, PROJECT_CONFIG, presetSelectProbe } from "./presetSelectOracle";
import { withSelectedPresets } from "./selectedPresetLines";

const h2c = "Bambu Lab H2C";
const p1s = "Bambu Lab P1S";
const h2cPreset = `${h2c} 0.4 nozzle`;
const p1sPreset = `${p1s} 0.4 nozzle`;
const h2cPla = "Bambu PLA Basic @BBL H2C 0.4 nozzle";
const p1sPla = "Bambu PLA Basic @BBL P1S 0.4 nozzle";
const cube = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
const h2cProject = fileURLToPath(new URL("../../tests/parity/h2c-startup-hotend.3mf", import.meta.url));
const printer = (page: Page) => page.getByRole("button", { name: "Printer preset", exact: true });
const status = (page: Page) => page.getByTestId("status");
const process = (page: Page) => page.getByTestId("process-settings");
const variants = (page: Page) => process(page).getByRole("radiogroup", { name: "Extruder variant", exact: true });
const variant = (page: Page, name: string) => variants(page).getByRole("radio", { name, exact: true });
const firstLayer = (page: Page) => process(page).getByRole("textbox", { name: "initial_layer_speed", exact: true });

test.use({ firstRunConfig: false });

async function startProject(page: Page, preset: string, model = cube) {
  await page.addInitScript((config) => localStorage.setItem("ares.config", JSON.stringify(config)), {
    ...FIRST_RUN_CONFIG,
    installedPrinters: { BBL: { [h2c]: ["0.4"], [p1s]: ["0.4"] } },
    installedFilaments: [h2cPla, p1sPla],
    printer: preset,
    printers: {
      [h2cPreset]: { filaments: [h2cPla], process: "0.20mm Standard @BBL H2C" },
      [p1sPreset]: { filaments: [p1sPla], process: "0.20mm Standard @BBL X1C" },
    },
  });
  await page.goto("/#/prepare");
  await expect(printer(page)).toHaveAttribute("title", preset, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(model);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
  // Advanced mode shows the Speed page (ModeSwitchButton::hit_test_selection picks the middle third).
  const mode = page.getByRole("slider", { name: "Settings mode" });
  const { width, height } = (await mode.boundingBox())!;
  await mode.click({ position: { x: width / 2, y: height / 2 } });
  await expect(mode).toHaveAttribute("aria-valuetext", "Advanced settings");
  await process(page).getByRole("tab", { name: "Speed", exact: true }).click();
}

/** Commits `text` like typing then leaving the field. */
async function commit(field: Locator, text: string) {
  await field.fill(text);
  await field.press("Enter");
}

async function saveProject(page: Page, path: string) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  const item = page.getByRole("menuitem", { name: "Save Project", exact: true });
  await expect(item).toBeEnabled();
  const [download] = await Promise.all([page.waitForEvent("download"), item.click()]);
  await download.saveAs(path);
  return JSON.parse(strFromU8(unzipSync(readFileSync(path))[PROJECT_CONFIG]));
}

async function sliceDownload(page: Page, path: string) {
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 120_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  await download.saveAs(path);
  return readFileSync(path, "utf8");
}

test("H2C edits the right nozzle slot of a process speed and keeps the left slot", async ({ page }, info) => {
  await startProject(page, h2cPreset);
  // The project the Native comparison opens is in Prime Saving.
  await page.getByRole("button", { name: "Purge mode", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Purge Mode Settings", exact: true });
  await dialog.getByRole("radio", { name: "Prime Saving", exact: true }).check();
  await dialog.getByRole("button", { name: "Confirm", exact: true }).click();
  await expect(dialog).toHaveCount(0);

  // Tab::generate_extruder_options: one tag per extruder, the first selected.
  await expect(variants(page).getByRole("radio")).toHaveText(["Left SF", "Right SF"]);
  await expect(variant(page, "Left SF")).toBeChecked();
  await expect(firstLayer(page)).toHaveValue("50");
  await variant(page, "Right SF").check();
  await expect(firstLayer(page)).toHaveValue("50");
  await commit(firstLayer(page), "55");
  await variant(page, "Left SF").check();
  await expect(firstLayer(page)).toHaveValue("50");
  await variant(page, "Right SF").check();
  await expect(firstLayer(page)).toHaveValue("55");
  // Quality holds the bound top_solid_infill_flow_ratio row.
  await process(page).getByRole("tab", { name: "Quality", exact: true }).click();
  await expect(variant(page, "Right SF")).toBeChecked();

  const saved = await saveProject(page, info.outputPath("right-55.3mf"));
  expect(saved.initial_layer_speed).toEqual(["50", "50", "50", "55", "50"]);
  expect(saved.prime_volume_mode).toBe("Saving");
  const gcode = await sliceDownload(page, info.outputPath("browser.gcode"));
  expect(gcode.split("\n")).toContain("; initial_layer_speed = 50,55");
});

test("P1S edits slot 0 of a process speed without an extruder switch", async ({ page }, info) => {
  await startProject(page, p1sPreset);
  await expect(firstLayer(page)).toHaveValue("50");
  await expect(variants(page)).toHaveCount(0);
  await commit(firstLayer(page), "55");
  await expect(firstLayer(page)).toHaveValue("55");
  const saved = await saveProject(page, info.outputPath("p1s-55.3mf"));
  expect(saved.initial_layer_speed).toEqual(["55", "50"]);
});

test("H2C slices a right nozzle slot edit like OrcaSlicer", async ({ page }, info) => {
  test.setTimeout(300_000);
  await startProject(page, h2cPreset, h2cProject);
  await variant(page, "Right SF").check();
  await commit(firstLayer(page), "55");
  const browser = normalize(await sliceDownload(page, info.outputPath("browser.gcode")), "Ares");
  writeFileSync(info.outputPath("browser.normalized.gcode"), browser);

  // The independent route: OrcaSlicer opens the project with the BBL presets installed and edits slot 3, as its
  // GUI saves this edit; its plater export slices on the oracles.
  const probe = presetSelectProbe();
  test.skip(probe === null, "OrcaSlicer preset selection probe unavailable");
  const selection = nativeSelection(probe!, `${info.outputPath("native-selection")}/`, h2cProject, ["BBL"], {
    process_edit: { initial_layer_speed: "50,50,50,55,50" },
  });
  const reference = platerExport(selection, h2cProject, info.outputPath("right-55.3mf"));
  const saved = JSON.parse(strFromU8(unzipSync(readFileSync(reference))[PROJECT_CONFIG]));
  expect(saved.initial_layer_speed).toEqual(["50", "50", "50", "55", "50"]);
  expect(saved.different_settings_to_system[0]).toBe("initial_layer_speed");
  for (const leg of ["official", "seeded"] as const) {
    const raw = orcaPlate(reference, 1, leg);
    test.skip(raw === null, `${leg} OrcaSlicer unavailable`);
    const native = withGuiConfig(
      withoutCliGroups(withSelectedPresets(raw!, selection), selection),
      selection,
      reference,
      leg,
    );
    writeFileSync(info.outputPath(`${leg}.normalized.gcode`), native);
    expect(native.split("\n")).toContain("; initial_layer_speed = 50,55");
    expect(browser === native, `browser equals ${leg} OrcaSlicer`).toBe(true);
  }
});

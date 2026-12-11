// An opened project slices with the presets the plater selected when it opened it (load_config_model,
// Plater.cpp:9622): a slice applies preset_bundle->full_config and selects nothing (Plater.cpp:11438-11442).
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { normalize } from "./orcaGcode";
import { platerExport, withoutCliGroups } from "./platerExport";
import { orcaPlate, withGuiConfig } from "./platerOracle";
import { nativeSelection, presetSelectProbe, PROJECT_CONFIG } from "./presetSelectOracle";
import { withSelectedPresets } from "./selectedPresetLines";

const fixture = (name: string) => fileURLToPath(new URL(`../../tests/parity/bbl-type1-tower/${name}`, import.meta.url));
// X1C, one nozzle; two filaments over three filament_extruder_variant entries (PresetBundle.cpp:6247-6260).
const X1C = fixture("two-categories.3mf");
// H2C, two nozzles, the same shape.
const H2C = fixture("h2c-0.8-right-tpu.3mf");

type Config = Record<string, string | string[]>;

/** Lowers filament 2's nozzle_temperature by 5, listing it in that filament's different_settings_to_system entry or not. */
const lowerSecondTemperature = (listed: boolean) => (config: Config) => {
  const values = [...(config.nozzle_temperature as string[])];
  values[1] = String(Number(values[1]) - 5);
  config.nozzle_temperature = values;
  if (listed) {
    const differences = config.different_settings_to_system as string[];
    differences[2] = differences[2] ? `${differences[2]};nozzle_temperature` : "nozzle_temperature";
  }
};

async function openProject(page: Page, file: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(file);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function expectOrcaSlice(page: Page, info: TestInfo, source: string, edit?: (config: Config) => void) {
  test.setTimeout(600_000);
  const entries = unzipSync(readFileSync(source));
  if (edit) {
    const config = JSON.parse(strFromU8(entries[PROJECT_CONFIG])) as Config;
    edit(config);
    entries[PROJECT_CONFIG] = strToU8(JSON.stringify(config));
  }
  const opened = info.outputPath("opened.3mf");
  writeFileSync(opened, zipSync(entries));

  await openProject(page, opened);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 300_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  await download.saveAs(info.outputPath("browser.gcode"));
  const browser = normalize(readFileSync(info.outputPath("browser.gcode"), "utf8"), "Ares");
  writeFileSync(info.outputPath("browser.normalized.gcode"), browser);

  const probe = presetSelectProbe();
  test.skip(probe === null, "OrcaSlicer preset selection probe unavailable");
  const selection = nativeSelection(probe!, `${info.outputPath("selection")}/`, opened, ["BBL"]);
  const reference = platerExport(selection, opened, info.outputPath("reference.3mf"));
  for (const leg of ["official", "seeded"] as const) {
    const native = orcaPlate(reference, 1, leg);
    test.skip(native === null, `${leg} OrcaSlicer unavailable`);
    const composed = withGuiConfig(
      withoutCliGroups(withSelectedPresets(native!, selection), selection),
      selection,
      reference,
      leg,
    );
    writeFileSync(info.outputPath(`native-${leg}.normalized.gcode`), composed);
    expect(browser === composed, `the browser slice equals ${leg} OrcaSlicer`).toBe(true);
  }
  return selection;
}

test("an opened X1C project with filament variants slices like OrcaSlicer", async ({ page }, info) => {
  const selection = await expectOrcaSlice(page, info, X1C);
  expect(selection.filament_presets).toEqual(["Bambu PLA Basic @BBL X1C", "Bambu Support For PLA/PETG @BBL X1C"]);
});

test("an unlisted filament edit is refreshed from the system filament like OrcaSlicer", async ({ page }, info) => {
  const selection = await expectOrcaSlice(page, info, X1C, lowerSecondTemperature(false));
  expect(selection.filament_presets[1]).toBe("Bambu Support For PLA/PETG @BBL X1C");
});

test("a listed filament edit is kept in a project filament like OrcaSlicer", async ({ page }, info) => {
  const selection = await expectOrcaSlice(page, info, X1C, lowerSecondTemperature(true));
  expect(selection.filament_presets[1]).toBe("Bambu Support For PLA/PETG @BBL X1C(opened.3mf)");
});

test("an opened two-nozzle H2C project with filament variants slices like OrcaSlicer", async ({ page }, info) => {
  await expectOrcaSlice(page, info, H2C);
});

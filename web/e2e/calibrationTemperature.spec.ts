import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { WINDOW_AMS_COUNTS } from "./orcaGcode";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/calibration-temperature/", import.meta.url));
const probe = process.env.ARES_CALIBRATION_BIN;

async function installCreality(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  const printer = page.getByRole("button", { name: "Printer preset", exact: true });
  await printer.click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Creality models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await printer.click();
  await page.getByRole("option", { name: "Creality Ender-3", exact: true }).click();
  await expect(printer).toHaveAttribute("title", "Creality Ender-3 0.4 nozzle", { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  const process = page.getByRole("button", { name: "Process preset", exact: true });
  await process.click();
  await page.getByRole("option", { name: "0.20mm Standard @Creality Ender3 0.4", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  const filament = page.getByRole("button", { name: "Filament 1 preset", exact: true });
  await filament.click();
  await page.getByRole("option", { name: "Generic PLA @Creality", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
}

const menu = (page: Page) => page.getByRole("button", { name: "Calibration", exact: true });
const dialog = (page: Page) => page.getByRole("dialog", { name: "Temperature calibration" });
const startInput = (page: Page) => dialog(page).getByLabel("Start temp:");
const endInput = (page: Page) => dialog(page).getByLabel("End temp:");

test("Calibration > Temperature dialog matches Temp_Calibration_Dlg and slices like the pinned probe", async ({
  page,
}, info) => {
  test.skip(!probe, "ARES_CALIBRATION_BIN is unset; the pinned calibration probe comparison did not run");
  test.setTimeout(300_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await installCreality(page);

  await menu(page).click();
  const calibration = page.getByRole("menu", { name: "Calibration" });
  await expect(
    calibration
      .getByRole("menuitem")
      .evaluateAll((items) => items.map((item) => item.getAttribute("aria-label") ?? item.textContent)),
  ).resolves.toEqual([
    "Temperature",
    "Max flowrate",
    "Pressure advance",
    "Flow ratio",
    "Retraction",
    "Cornering",
    "Input Shaping",
    "VFA",
    "Calibration Guide",
  ]);
  await expect(calibration.getByRole("menuitem", { name: "Temperature" })).toBeEnabled();
  await calibration.getByRole("menuitem", { name: "Temperature" }).click();

  const temp = dialog(page);
  await expect(temp).toBeVisible();
  await expect(temp.getByRole("heading", { name: "Temperature calibration" })).toBeVisible();
  await expect(temp.getByRole("group", { name: "Filament type" }).locator("label")).toHaveText([
    "PLA",
    "ABS/ASA",
    "PETG",
    "PCTG",
    "TPU",
    "PA-CF",
    "PET-CF",
    "Custom",
  ]);
  await expect(temp.getByRole("radio", { name: "PLA", exact: true })).toBeChecked();
  await expect(startInput(page)).toHaveValue("230");
  await expect(endInput(page)).toHaveValue("190");
  await expect(dialog(page).getByLabel("Temp step:")).toHaveValue("5");
  await expect(dialog(page).getByLabel("Temp step:")).toBeDisabled();
  await expect(dialog(page).getByRole("checkbox", { name: "Auto-scale for nozzle" })).toBeChecked();
  await expect(dialog(page).getByRole("group", { name: "Test model" })).toHaveCount(0);
  await expect(dialog(page).getByRole("button", { name: "Wiki Guide" })).toHaveAttribute(
    "title",
    "Wiki Guide\nhttps://www.orcaslicer.com/wiki/temp_calib",
  );

  // Filament type presets reset the range.
  await dialog(page).getByRole("radio", { name: "PETG", exact: true }).check();
  await expect(startInput(page)).toHaveValue("250");
  await expect(endInput(page)).toHaveValue("230");
  await dialog(page).getByRole("radio", { name: "PLA", exact: true }).check();

  // Blur validation clamps to 155..500 and lowers to a multiple of 5.
  await startInput(page).fill("503");
  await startInput(page).blur();
  const rangeWarning = dialog(page).getByRole("alertdialog", { name: "Temperature calibration warning" });
  await expect(rangeWarning).toContainText("Supported range: 170℃ - 500℃");
  await rangeWarning.getByRole("button", { name: "OK" }).click();
  await expect(startInput(page)).toHaveValue("500");

  // Invalid range refused on OK with the original message.
  await startInput(page).fill("190");
  await dialog(page).getByRole("button", { name: "OK", exact: true }).click();
  const invalid = dialog(page).getByRole("alertdialog", { name: "Temperature calibration warning" });
  await expect(invalid).toContainText(
    /Please input valid values:\s*Start temp: <= 500\s*End temp: >= 155\s*Start temp >= End temp \+ 5/,
  );
  await invalid.getByRole("button", { name: "OK" }).click();
  await expect(temp).toBeVisible();
  await startInput(page).fill("230");

  await dialog(page).getByRole("button", { name: "OK", exact: true }).click();
  await expect(temp).toBeHidden({ timeout: 60_000 });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 120_000 });
  await expect(page.locator(".titlebar-title")).toHaveText("*Nozzle temperature test - Ares");
  await expect(page.getByTestId("object-list").getByRole("treeitem", { name: "temperature_tower.drc" })).toBeVisible();

  // Slice in the browser and save the prepared project for the pinned probe.
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  const [gcodeDownload] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code" }).click(),
  ]);
  const browserGcode = `${artifacts}browser.gcode`;
  await gcodeDownload.saveAs(browserGcode);

  await page.getByRole("button", { name: "File", exact: true }).click();
  const saveDialog = page.getByRole("dialog", { name: "Save file as", exact: true });
  const projectDownloadPromise = page.waitForEvent("download");
  await page.getByRole("menuitem", { name: "Save Project", exact: true }).click();
  await expect(saveDialog).toBeVisible();
  await saveDialog.getByRole("button", { name: "Save", exact: true }).click();
  const projectDownload = await projectDownloadPromise;
  const savedProject = `${artifacts}prepared.3mf`;
  await projectDownload.saveAs(savedProject);

  // The probe runs Native libslic3r's Print::set_calib_params on the saved prepared project.
  const output = `${artifacts}probe.gcode`;
  const receipt = `${artifacts}probe.json`;
  const data = `${artifacts}probe-data/`;
  mkdirSync(data, { recursive: true });
  // The probe composes its config without a preset bundle; keep the preset metadata key
  // the saved CLI project carries so the config block matches Native byte-for-byte.
  const archive = unzipSync(readFileSync(savedProject));
  const settings = JSON.parse(strFromU8(archive["Metadata/project_settings.config"]));
  if (!("plugins" in settings)) settings.plugins = [];
  archive["Metadata/project_settings.config"] = strToU8(JSON.stringify(settings));
  const probeInput = `${artifacts}probe-input.3mf`;
  writeFileSync(probeInput, zipSync(archive));
  execFileSync(
    probe!,
    ["temp_tower", "230", "190", probeInput, `${repositoryRoot}OrcaSlicer/resources`, data, output, receipt],
    {
      env: { ...process.env, LC_ALL: "C", TZ: "UTC", ORCA_REPLAY_SEED: "0" },
      stdio: ["ignore", "pipe", "pipe"],
    },
  );
  const strip = (gcode: string) =>
    gcode
      .replace(/^; generated by .+$/m, "; generated by <SLICER>")
      .replace(/^(; generated by .+) on \d{4}-\d{1,2}-\d{1,2} at \d{1,2}:\d{1,2}:\d{1,2}$/gm, "$1 on <DATE> at <TIME>")
      .replace(/^; extruder_ams_count = .*$/m, `; extruder_ams_count = ${WINDOW_AMS_COUNTS}`);
  expect(strip(readFileSync(browserGcode, "utf8"))).toBe(strip(readFileSync(output, "utf8")));
  writeFileSync(`${artifacts}result.json`, JSON.stringify({ start: 230, end: 190, equal: true }, null, 2));
  expect(errors).toEqual([]);
  void info;
});

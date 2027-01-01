import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { WINDOW_AMS_COUNTS } from "./orcaGcode";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/calibration-pressure-advance/", import.meta.url));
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
const dialog = (page: Page) => page.getByRole("dialog", { name: "PA Calibration" });

test("Calibration > Pressure advance dialog matches PA_Calibration_Dlg and slices like the pinned probe", async ({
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
  const advance = calibration.getByRole("menuitem", { name: "Pressure advance" });
  await expect(advance).toBeEnabled();
  await advance.click();

  const pa = dialog(page);
  await expect(pa).toBeVisible();
  await expect(pa.getByRole("heading", { name: "PA Calibration" })).toBeVisible();
  await expect(pa.getByRole("group", { name: "Extruder type" }).locator("label")).toHaveText(["DDE", "Bowden"]);
  await expect(pa.getByRole("radio", { name: "DDE", exact: true })).toBeChecked();
  await expect(pa.getByRole("group", { name: "Method" }).locator("label")).toHaveText([
    "PA Tower",
    "PA Line",
    "PA Pattern",
  ]);
  await expect(pa.getByRole("radio", { name: "PA Tower", exact: true })).toBeChecked();
  await expect(pa.getByRole("radio", { name: "PA Line", exact: true })).toBeDisabled();
  await expect(pa.getByRole("radio", { name: "PA Pattern", exact: true })).toBeDisabled();
  await expect(pa.getByLabel("Start PA:")).toHaveValue("0.0");
  await expect(pa.getByLabel("End PA:")).toHaveValue("0.1");
  await expect(pa.getByLabel("PA step:")).toHaveValue("0.002");
  await expect(pa.getByLabel("Print numbers")).toBeDisabled();
  await expect(pa.getByLabel("Accelerations:")).toBeDisabled();
  await expect(pa.getByLabel("Speeds:")).toBeDisabled();
  await expect(pa.getByRole("button", { name: "Wiki Guide" })).toHaveAttribute(
    "title",
    "Wiki Guide\nhttps://www.orcaslicer.com/wiki/pressure_advance_calib",
  );

  // Bowden defaults match PA_Calibration_Dlg::reset_params.
  await pa.getByRole("radio", { name: "Bowden", exact: true }).check();
  await expect(pa.getByLabel("End PA:")).toHaveValue("1.0");
  await expect(pa.getByLabel("PA step:")).toHaveValue("0.02");
  await pa.getByRole("radio", { name: "DDE", exact: true }).check();
  await expect(pa.getByLabel("End PA:")).toHaveValue("0.1");
  await expect(pa.getByLabel("PA step:")).toHaveValue("0.002");

  // Invalid values refused on OK with the original message.
  await pa.getByLabel("Start PA:").fill("-0.1");
  await pa.getByRole("button", { name: "OK", exact: true }).click();
  const invalid = pa.getByRole("alertdialog", { name: "PA Calibration warning" });
  await expect(invalid).toContainText(
    /Please input valid values:\s*Start PA: >= 0\.0\s*End PA: > Start PA\s*PA step: >= 0\.001/,
  );
  await invalid.getByRole("button", { name: "OK" }).click();
  await expect(pa).toBeVisible();
  await pa.getByLabel("Start PA:").fill("0.0");
  await pa.getByLabel("End PA:").fill("0.05");

  await pa.getByRole("button", { name: "OK", exact: true }).click();
  await expect(pa).toBeHidden({ timeout: 60_000 });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 120_000 });
  await expect(page.locator(".titlebar-title")).toHaveText("*Pressure Advance Test - Ares");
  await expect(page.getByTestId("object-list").getByRole("treeitem", { name: "tower_with_seam.drc" })).toBeVisible();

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

  const output = `${artifacts}probe.gcode`;
  const receipt = `${artifacts}probe.json`;
  const data = `${artifacts}probe-data/`;
  mkdirSync(data, { recursive: true });
  const archive = unzipSync(readFileSync(savedProject));
  const settings = JSON.parse(strFromU8(archive["Metadata/project_settings.config"]));
  if (!("plugins" in settings)) settings.plugins = [];
  archive["Metadata/project_settings.config"] = strToU8(JSON.stringify(settings));
  const probeInput = `${artifacts}probe-input.3mf`;
  writeFileSync(probeInput, zipSync(archive));
  execFileSync(
    probe!,
    ["pa_prepare", "0.0", "0.05", probeInput, `${repositoryRoot}OrcaSlicer/resources`, data, output, receipt, "0.002"],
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
  writeFileSync(
    `${artifacts}result.json`,
    JSON.stringify({ start: 0.0, end: 0.05, step: 0.002, equal: true }, null, 2),
  );
  expect(errors).toEqual([]);
  void info;
});

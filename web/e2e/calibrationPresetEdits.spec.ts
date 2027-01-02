import { mkdirSync, readFileSync, rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { chooseProjectDrop, projectDropDialog } from "./projectDrop";

const artifacts = fileURLToPath(new URL("../../target/web-e2e/calibration-preset-edits/", import.meta.url));
const processButton = (page: Page) => page.getByRole("button", { name: "Process preset", exact: true });
const filamentButton = (page: Page) => page.getByRole("button", { name: "Filament 1 preset", exact: true });
const option = (page: Page, name: string) => page.getByRole("option", { name, exact: true });

async function installCreality(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({
    timeout: 30_000,
  });
  const printer = page.getByRole("button", {
    name: "Printer preset",
    exact: true,
  });
  await printer.click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Creality models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await printer.click();
  await option(page, "Creality Ender-3").click();
  await expect(printer).toHaveAttribute("title", "Creality Ender-3 0.4 nozzle", { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, {
    timeout: 60_000,
  });
  await processButton(page).click();
  await option(page, "0.20mm Standard @Creality Ender3 0.4").click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, {
    timeout: 60_000,
  });
  await filamentButton(page).click();
  await option(page, "Generic PLA @Creality").click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, {
    timeout: 60_000,
  });
}

const unsaved = (page: Page) => page.getByRole("dialog", { name: "Transfer or discard changes", exact: true });

async function discardUnsaved(page: Page) {
  const dialog = unsaved(page);
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Discard", exact: true }).click();
  await expect(dialog).toHaveCount(0);
}

async function noUnsaved(page: Page) {
  await expect(unsaved(page)).toHaveCount(0);
}

async function sliceConfig(page: Page, filename: string) {
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", {
    timeout: 240_000,
  });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code" }).click(),
  ]);
  const path = `${artifacts}${filename}`;
  await download.saveAs(path);
  const lines = readFileSync(path, "utf8").split("\n");
  const start = lines.indexOf("; CONFIG_BLOCK_START");
  const end = lines.indexOf("; CONFIG_BLOCK_END");
  expect(start).toBeGreaterThanOrEqual(0);
  expect(end).toBeGreaterThan(start + 1);
  return (key: string) => {
    const prefix = `; ${key} = `;
    return lines
      .slice(start + 1, end)
      .find((line) => line.startsWith(prefix))
      ?.slice(prefix.length);
  };
}

test("calibration tower keeps edited presets through selection, edits, save and reopen", async ({ page }, info) => {
  test.setTimeout(420_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await installCreality(page);

  await page.getByRole("button", { name: "Calibration", exact: true }).click();
  await page.getByRole("menu", { name: "Calibration" }).getByRole("menuitem", { name: "Pressure advance" }).click();
  const pa = page.getByRole("dialog", { name: "PA Calibration" });
  await expect(pa).toBeVisible();
  await pa.getByLabel("End PA:").fill("0.05");
  await pa.getByRole("button", { name: "OK", exact: true }).click();
  await expect(pa).toBeHidden({ timeout: 60_000 });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 120_000,
  });

  const initial = await sliceConfig(page, "initial.gcode");
  expect(initial("nozzle_temperature")).toBe("220");
  expect(initial("slow_down_layer_time")).toBe("1");
  expect(Number(initial("outer_wall_speed"))).toBeGreaterThan(100);

  // (a) another filament replaces the edited filament preset; the process edit stays.
  // The changed filament asks with Transfer or discard changes; Discard drops only its edit.
  await filamentButton(page).click();
  await option(page, "Generic ABS @Creality").click();
  await discardUnsaved(page);
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, {
    timeout: 60_000,
  });
  const newFilament = await sliceConfig(page, "new-filament.gcode");
  expect(newFilament("nozzle_temperature")).toBe("260");
  expect(newFilament("slow_down_layer_time")).toBe("3");
  expect(Number(newFilament("outer_wall_speed"))).toBeGreaterThan(100);

  // (b) another process replaces the edited process preset; the new process values count.
  // The changed process asks with Transfer or discard changes; Discard drops its edit.
  await processButton(page).click();
  await option(page, "0.12mm Fine @Creality Ender3 0.4").click();
  await discardUnsaved(page);
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, {
    timeout: 60_000,
  });
  const newProcess = await sliceConfig(page, "new-process.gcode");
  expect(newProcess("layer_height")).toBe("0.12");
  expect(newProcess("outer_wall_speed")).toBe("40");
  expect(newProcess("nozzle_temperature")).toBe("260");

  // (c) editing a process value overrides the selected process; an edit asks no dialog.
  const layerHeight = page.getByRole("textbox", {
    name: "layer_height",
    exact: true,
  });
  await layerHeight.fill("0.3");
  await layerHeight.press("Enter");
  await expect(layerHeight).toHaveValue("0.3");
  await noUnsaved(page);
  const edited = await sliceConfig(page, "edited-process.gcode");
  expect(edited("layer_height")).toBe("0.3");
  expect(edited("outer_wall_speed")).toBe("40");
  expect(edited("nozzle_temperature")).toBe("260");

  // (d) saving keeps the selection and edits; reopening the project slices the same values.
  // Save Project asks Save file as because the project has no file name yet; Save downloads it.
  await page.getByRole("button", { name: "File", exact: true }).click();
  const saveDialog = page.getByRole("dialog", { name: "Save file as", exact: true });
  const projectDownloadPromise = page.waitForEvent("download");
  await page.getByRole("menuitem", { name: "Save Project", exact: true }).click();
  await expect(saveDialog).toBeVisible();
  await saveDialog.getByRole("button", { name: "Save", exact: true }).click();
  const projectDownload = await projectDownloadPromise;
  const saved = `${artifacts}saved.3mf`;
  await projectDownload.saveAs(saved);
  await page.getByTestId("import-input").setInputFiles(saved);
  // Opening the saved 3MF asks Drop project file; Open as project then asks Load project
  // about the changed process; Discard loads the saved project.
  await expect(projectDropDialog(page)).toBeVisible();
  await chooseProjectDrop(page, "Open as project");
  const loadProject = page.getByRole("dialog", { name: "Load project", exact: true });
  await expect(loadProject).toBeVisible();
  await loadProject.getByRole("button", { name: "Discard", exact: true }).click();
  await expect(loadProject).toHaveCount(0);
  await expect(page.getByTestId("status")).toContainText(/Ready to slice|Slice complete/, { timeout: 120_000 });
  const reopened = await sliceConfig(page, "reopened.gcode");
  expect(reopened("outer_wall_speed")).toBe("40");
  expect(reopened("layer_height")).toBe("0.3");
  expect(reopened("nozzle_temperature")).toBe("260");
  expect(reopened("slow_down_layer_time")).toBe("3");
  expect(errors).toEqual([]);
  void info;
});

test("calibration edits reset on A -> B -> A and on another printer", async ({ page }) => {
  test.setTimeout(420_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  await installCreality(page);
  const originalSlowDown = "8";
  const originalTemperature = "220";

  await page.getByRole("button", { name: "Calibration", exact: true }).click();
  await page.getByRole("menu", { name: "Calibration" }).getByRole("menuitem", { name: "Pressure advance" }).click();
  const pa = page.getByRole("dialog", { name: "PA Calibration" });
  await expect(pa).toBeVisible();
  await pa.getByLabel("End PA:").fill("0.05");
  await pa.getByRole("button", { name: "OK", exact: true }).click();
  await expect(pa).toBeHidden({ timeout: 60_000 });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 120_000,
  });
  const calibrated = await sliceConfig(page, "calibrated.gcode");
  expect(calibrated("slow_down_layer_time")).toBe("1");
  expect(Number(calibrated("outer_wall_speed"))).toBeGreaterThan(100);

  // A -> B -> A: the filament edit belongs to A and is gone after another filament.
  // A -> B asks about the changed filament; Discard drops it. B -> A asks nothing.
  await filamentButton(page).click();
  await option(page, "Generic ABS @Creality").click();
  await discardUnsaved(page);
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, {
    timeout: 60_000,
  });
  await filamentButton(page).click();
  await option(page, "Generic PLA @Creality").click();
  await noUnsaved(page);
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, {
    timeout: 60_000,
  });
  const back = await sliceConfig(page, "back-to-a.gcode");
  expect(back("slow_down_layer_time")).toBe(originalSlowDown);
  expect(back("nozzle_temperature")).toBe(originalTemperature);
  expect(Number(back("outer_wall_speed"))).toBeGreaterThan(100);
  // The tower stays cut at 26 mm (130 layers of 0.2 mm), not the 60 mm DRC.
  expect(readFileSync(`${artifacts}back-to-a.gcode`, "utf8")).toContain("; total layers count = 130");

  // Another printer drops the calibration drafts; the selected presets' own values count.
  // The changed process asks on the printer switch; Discard drops it. The process and filament
  // picks after it ask nothing.
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await option(page, "Creality Ender-3 Pro").click();
  await discardUnsaved(page);
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, {
    timeout: 60_000,
  });
  await processButton(page).click();
  await option(page, "0.20mm Standard @Creality Ender3 Pro 0.4").click();
  await noUnsaved(page);
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, {
    timeout: 60_000,
  });
  await filamentButton(page).click();
  await option(page, "Generic PLA @Creality").click();
  await noUnsaved(page);
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, {
    timeout: 60_000,
  });
  const other = await sliceConfig(page, "other-printer.gcode");
  expect(other("slow_down_layer_time")).not.toBe("1");
  expect(Number(other("outer_wall_speed"))).toBeLessThan(100);
});

test("starting a PA tower keeps an edited process value the tower does not touch", async ({ page }) => {
  test.setTimeout(420_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await installCreality(page);
  const layerHeight = page.getByRole("textbox", { name: "layer_height", exact: true });
  await layerHeight.fill("0.3");
  await layerHeight.press("Enter");
  await expect(layerHeight).toHaveValue("0.3");
  await expect(page.getByTestId("process-edited")).toContainText("1 modified option");
  await noUnsaved(page);

  // Starting the tower keeps the edited process and asks no dialog.
  await page.getByRole("button", { name: "Calibration", exact: true }).click();
  await page.getByRole("menu", { name: "Calibration" }).getByRole("menuitem", { name: "Pressure advance" }).click();
  const pa = page.getByRole("dialog", { name: "PA Calibration" });
  await expect(pa).toBeVisible();
  await pa.getByLabel("End PA:").fill("0.05");
  await pa.getByRole("button", { name: "OK", exact: true }).click();
  await expect(pa).toBeHidden({ timeout: 60_000 });
  const presetChanges = page.getByRole("dialog", { name: "Creating a new project", exact: true });
  await expect(presetChanges).toBeVisible();
  await presetChanges.getByRole("button", { name: "Transfer", exact: true }).click();
  await expect(presetChanges).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 120_000,
  });
  await expect(page.getByTestId("process-edited")).toContainText("modified option");
  const tower = await sliceConfig(page, "tower-edited-process.gcode");
  expect(tower("layer_height")).toBe("0.3");
  expect(errors).toEqual([]);
});

test("starting a PA tower uses edited filament and printer presets", async ({ page }) => {
  test.setTimeout(420_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  await installCreality(page);
  const mode = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await mode.boundingBox())!;
  await mode.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(mode).toHaveAttribute("aria-valuetext", "Expert settings");
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("tab", { name: "Filament", exact: true }).click();
  const field = dialog.getByRole("textbox", { name: "filament_max_volumetric_speed", exact: true });
  const original = Number(await field.inputValue());
  const edited = original * 2;
  await field.fill(String(edited));
  await field.blur();
  await expect(field).toHaveValue(String(edited));
  await dialog.locator("button.close").first().click();
  await page.getByRole("button", { name: "Calibration", exact: true }).click();
  await page.getByRole("menu", { name: "Calibration" }).getByRole("menuitem", { name: "Pressure advance" }).click();
  const pa = page.getByRole("dialog", { name: "PA Calibration" });
  await expect(pa).toBeVisible();
  await pa.getByLabel("End PA:").fill("0.05");
  await pa.getByRole("button", { name: "OK", exact: true }).click();
  await expect(pa).toBeHidden({ timeout: 60_000 });
  const presetChanges = page.getByRole("dialog", { name: "Creating a new project", exact: true });
  await expect(presetChanges).toBeVisible();
  await presetChanges.getByRole("button", { name: "Transfer", exact: true }).click();
  await expect(presetChanges).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 120_000 });
  const tower = await sliceConfig(page, "edited-filament.gcode");
  const lineWidth = Number(tower("line_width"));
  const layerHeight = Number(tower("layer_height"));
  const flow = layerHeight * (lineWidth - layerHeight * (1 - Math.PI / 4));
  expect(Number(tower("outer_wall_speed"))).toBeCloseTo(edited / flow, 0);
});

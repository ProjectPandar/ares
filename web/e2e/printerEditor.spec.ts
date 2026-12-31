import { mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { project, saveProject, slicePlate } from "./mixedFilamentProject";

test.use({ firstRunConfig: false });

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/printer-editor/`;
const h2cFixture = `${root}tests/parity/h2c-auto-flush-hybrid/control.3mf`;

const select = (page: Page, name: string) => page.getByRole("combobox", { name, exact: true });
const card = (page: Page, title: string) => page.getByRole("group", { name: title, exact: true });
const nozzleFilaments = (page: Page, nozzle: string) =>
  card(page, nozzle)
    .getByRole("button")
    .evaluateAll((buttons) => buttons.map((button) => button.textContent!.trim()));

const INSTALLED_PRINTERS = {
  BBL: {
    "Bambu Lab P1S": ["0.4"],
    "Bambu Lab X1 Carbon": ["0.4"],
    "Bambu Lab H2C": ["0.4"],
    "Bambu Lab H2D": ["0.4"],
  },
  Custom: { "Generic Klipper Printer": ["0.2", "0.4", "0.6", "0.8"] },
};

async function developerConfig(page: Page) {
  await page.addInitScript((config) => localStorage.setItem("ares.config", JSON.stringify(config)), {
    ...FIRST_RUN_CONFIG,
    installedPrinters: INSTALLED_PRINTERS,
    developerMode: true,
  });
}

async function openFixture(page: Page, path: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function openPrinterSettings(page: Page) {
  await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Printer settings", exact: true });
  await expect(dialog).toBeVisible();
  return dialog;
}

async function savePrinter(page: Page, name: string, detach = false) {
  const dialog = await openPrinterSettings(page);
  await dialog.getByRole("button", { name: "Save As", exact: true }).click();
  const save = page.getByRole("dialog", { name: "Save preset", exact: true });
  const nameField = save.getByRole("textbox");
  await expect.poll(() => nameField.inputValue()).not.toBe("");
  await nameField.fill(name);
  await expect(nameField).toHaveValue(name);
  if (detach) await save.getByRole("checkbox").check();
  await save.getByRole("button", { name: "OK", exact: true }).click();
  await expect(save).toHaveCount(0, { timeout: 60_000 });
  await dialog.locator("header button.close").first().click();
  await expect(dialog).toHaveCount(0);
}

async function deletePrinter(page: Page) {
  const dialog = await openPrinterSettings(page);
  await dialog.getByRole("button", { name: "Delete", exact: true }).click();
  const confirm = page.getByRole("dialog", { name: "Delete Preset", exact: true });
  await expect(confirm).toBeVisible();
  await confirm.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(confirm).toHaveCount(0);
  await dialog.locator("header button.close").first().click();
  await expect(dialog).toHaveCount(0);
}

test("printer draft reaches G-code and different_settings and clears on printer switch", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  const input = project(`${artifacts}input.3mf`, () => {});
  await openFixture(page, input);

  const printer = page.getByRole("button", { name: "Printer preset", exact: true });
  await printer.click();
  await page.getByRole("option", { name: "Bambu Lab X1 Carbon", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect(printer).toHaveAttribute("title", "Bambu Lab X1 Carbon 0.4 nozzle", { timeout: 60_000 });

  const dialog = await openPrinterSettings(page);
  const height = dialog.getByRole("textbox", { name: "printable_height", exact: true });
  await height.fill("200");
  await height.blur();
  await expect(dialog.getByTestId("printer-edited")).toContainText("1 modified option");
  await dialog.locator("header button.close").first().click();

  const saved = `${artifacts}edited.3mf`;
  const config = await saveProject(page, saved);
  expect(JSON.stringify(config.different_settings_to_system)).toContain("printable_height");
  const capture = `${artifacts}edited.gcode`;
  const gcode = await slicePlate(page, capture);
  expect(gcode).toMatch(/^; printable_height = 200$/m);

  await printer.click();
  await page.getByRole("option", { name: "Bambu Lab P1S", exact: true }).click();
  const switchPrompt = page.getByRole("dialog", { name: "Transfer or discard changes", exact: true });
  await expect(switchPrompt).toBeVisible();
  await switchPrompt.getByRole("button", { name: "Discard", exact: true }).click();
  await expect(switchPrompt).toHaveCount(0);
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect(printer).toHaveAttribute("title", /Bambu Lab P1S/);
  const cleared = await openPrinterSettings(page);
  await expect(cleared.getByTestId("printer-edited")).toContainText("0 modified options");
  await expect(cleared.getByRole("textbox", { name: "printable_height", exact: true })).not.toHaveValue("200");
  await cleared.locator("header button.close").first().click();
});

test("printer Save As follows the base and detached roots; Delete selects the base or neighbours", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openFixture(
    page,
    project(`${artifacts}saves.3mf`, () => {}),
  );
  const printer = page.getByRole("button", { name: "Printer preset", exact: true });
  await printer.click();
  await page.getByRole("option", { name: "Bambu Lab P1S", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });

  await savePrinter(page, "Printer A");
  await expect(printer).toHaveAttribute("title", "Printer A", { timeout: 60_000 });
  await savePrinter(page, "Printer B");
  await expect(printer).toHaveAttribute("title", "Printer B", { timeout: 60_000 });
  await savePrinter(page, "Printer C");
  await expect(printer).toHaveAttribute("title", "Printer C", { timeout: 60_000 });

  await printer.click();
  await page.getByRole("option", { name: "Printer B", exact: true }).click();
  await expect(printer).toHaveAttribute("title", "Printer B", { timeout: 60_000 });
  await deletePrinter(page);
  await expect(printer).toHaveAttribute("title", "Bambu Lab P1S 0.4 nozzle", { timeout: 60_000 });

  await savePrinter(page, "Z Detached A", true);
  await expect(printer).toHaveAttribute("title", "Z Detached A", { timeout: 60_000 });
  await savePrinter(page, "Z Detached B", true);
  await expect(printer).toHaveAttribute("title", "Z Detached B", { timeout: 60_000 });
  await savePrinter(page, "Z Detached C", true);
  await expect(printer).toHaveAttribute("title", "Z Detached C", { timeout: 60_000 });
  await printer.click();
  await page.getByRole("option", { name: "Z Detached B", exact: true }).click();
  await expect(printer).toHaveAttribute("title", "Z Detached B", { timeout: 60_000 });
  await deletePrinter(page);
  await expect(printer).toHaveAttribute("title", "Z Detached C", { timeout: 60_000 });
  await deletePrinter(page);
  await expect(printer).toHaveAttribute("title", "Z Detached A", { timeout: 60_000 });
});

test("H2C Save As keeps flow types, manual map, nozzle counts and selection; Delete returns to base", async ({
  page,
}) => {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openFixture(page, h2cFixture);
  const printer = page.getByRole("button", { name: "Printer preset", exact: true });
  await printer.click();
  await page.getByRole("option", { name: "Bambu Lab H2C", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect(printer).toHaveAttribute("title", "Bambu Lab H2C 0.4 nozzle", { timeout: 60_000 });
  await select(page, "Right Nozzle flow").selectOption("High Flow");
  const grouping = page.getByRole("radiogroup", { name: "Filament grouping" });
  await grouping.getByRole("radio", { name: /Custom Mode/ }).check();
  await page.getByRole("button", { name: "Move filament 1 to the right nozzle" }).click();
  await card(page, "Right Nozzle").getByRole("button", { name: "Edit nozzle count", exact: true }).click();
  const countDialog = page.getByRole("dialog", { name: "Set nozzle count", exact: true });
  await expect(countDialog).toBeVisible();
  await countDialog.getByRole("combobox").first().selectOption("3");
  await countDialog.getByRole("button", { name: "Confirm", exact: true }).click();
  await expect(countDialog).toHaveCount(0);
  await expect(card(page, "Right Nozzle").locator("legend")).toHaveText("Right Nozzle (3)");
  const rightLegend = (await card(page, "Right Nozzle").locator("legend").textContent())!;
  const rightFilaments = await nozzleFilaments(page, "Right Nozzle");
  const leftFilaments = await nozzleFilaments(page, "Left Nozzle");
  const processTitle = await page.getByRole("button", { name: "Process preset", exact: true }).getAttribute("title");
  const filamentTitles = await page
    .getByRole("button", { name: /^Filament \d+ preset$/ })
    .evaluateAll((buttons) => buttons.map((button) => button.getAttribute("title")));

  await savePrinter(page, "H2C Copy");
  await expect(printer).toHaveAttribute("title", "H2C Copy", { timeout: 60_000 });
  await expect(select(page, "Left Nozzle flow")).toHaveValue("Standard");
  await expect(select(page, "Right Nozzle flow")).toHaveValue("High Flow");
  await expect(grouping.getByRole("radio", { name: /Custom Mode/ })).toBeChecked();
  expect(await nozzleFilaments(page, "Left Nozzle")).toEqual(leftFilaments);
  expect(await nozzleFilaments(page, "Right Nozzle")).toEqual(rightFilaments);
  expect(rightFilaments.length).toBeGreaterThan(0);
  await expect(card(page, "Right Nozzle").locator("legend")).toHaveText(rightLegend);
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toHaveAttribute(
    "title",
    processTitle!,
  );
  expect(
    await page
      .getByRole("button", { name: /^Filament \d+ preset$/ })
      .evaluateAll((buttons) => buttons.map((button) => button.getAttribute("title"))),
  ).toEqual(filamentTitles);
  const stored = await page.evaluate(() => JSON.parse(localStorage.getItem("ares.config")!));
  expect(stored.nozzleVolumeTypes["Bambu Lab H2C 0.4 nozzle"]).toEqual(["Standard", "High Flow"]);
  expect(stored.nozzleVolumeTypes["H2C Copy"]).toBeUndefined();

  await deletePrinter(page);
  await expect(printer).toHaveAttribute("title", "Bambu Lab H2C 0.4 nozzle", { timeout: 60_000 });
});

test("process Save As and Delete select the base process again", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openFixture(
    page,
    project(`${artifacts}process.3mf`, () => {}),
  );
  const printer = page.getByRole("button", { name: "Printer preset", exact: true });
  await printer.click();
  await page.getByRole("option", { name: "Bambu Lab X1 Carbon", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  const process = page.getByRole("button", { name: "Process preset", exact: true });
  await expect(process).toHaveAttribute("title", "0.20mm Standard @BBL X1C", { timeout: 60_000 });
  await page.getByTestId("process-settings").getByRole("button", { name: "Save As", exact: true }).click();
  const save = page.getByRole("dialog", { name: "Save preset", exact: true });
  const nameField = save.getByRole("textbox");
  await expect.poll(() => nameField.inputValue()).not.toBe("");
  await nameField.fill("Custom Process");
  await expect(nameField).toHaveValue("Custom Process");
  await save.getByRole("button", { name: "OK", exact: true }).click();
  await expect(save).toHaveCount(0, { timeout: 60_000 });
  await expect(process).toHaveAttribute("title", "Custom Process", { timeout: 60_000 });
  await page.getByTestId("process-settings").getByRole("button", { name: "Delete", exact: true }).click();
  const confirm = page.getByRole("dialog", { name: "Delete Preset", exact: true });
  await expect(confirm).toBeVisible();
  await confirm.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(process).toHaveAttribute("title", "0.20mm Standard @BBL X1C", { timeout: 60_000 });
});

const presetNames = async (page: Page, combo: string) => {
  await page.getByRole("button", { name: combo, exact: true }).click();
  const options = await page.getByRole("listbox", { name: combo, exact: true }).getByRole("option").allTextContents();
  await page.keyboard.press("Escape");
  return options;
};

function importedPreset(file: string, document: Record<string, unknown>) {
  writeFileSync(file, JSON.stringify(document));
  return file;
}

async function importPresets(page: Page, files: string[]) {
  await page.getByTestId("preset-import-input").setInputFiles(files);
}

const processPreset = (name: string, compatible: string[], inherits: string) => ({
  from: "User",
  name,
  print_settings_id: name,
  inherits,
  compatible_printers: compatible,
  version: "2.5.5.0",
});
const filamentPreset = (name: string, compatible: string[], inherits: string) => ({
  from: "User",
  name,
  filament_settings_id: [name],
  inherits,
  compatible_printers: compatible,
  version: "2.5.5.0",
});

test("deleting a root user printer asks with attached presets and deletes only those made for it", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openFixture(
    page,
    project(`${artifacts}attached.3mf`, () => {}),
  );
  const combo = (name: string) => page.getByRole("button", { name, exact: true });
  await combo("Printer preset").click();
  await page.getByRole("option", { name: "Bambu Lab P1S", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await savePrinter(page, "Shop Printer", true);
  await expect(combo("Printer preset")).toHaveAttribute("title", "Shop Printer", { timeout: 60_000 });
  const base = "0.20mm Standard @BBL X1C";
  await importPresets(page, [
    importedPreset(
      `${artifacts}shop-filament.json`,
      filamentPreset("Shop Filament", ["Shop Printer"], "Bambu PLA Basic @BBL P1S 0.4 nozzle"),
    ),
    importedPreset(`${artifacts}shop-process.json`, processPreset("Shop Process", ["Shop Printer"], base)),
    importedPreset(
      `${artifacts}shared-process.json`,
      processPreset("Shared Process", ["Shop Printer", "Bambu Lab P1S 0.4 nozzle"], base),
    ),
    importedPreset(
      `${artifacts}shared-child.json`,
      processPreset("Shared Child", ["Shop Printer", "Bambu Lab P1S 0.4 nozzle"], "Shared Process"),
    ),
  ]);
  await expect.poll(() => presetNames(page, "Process preset"), { timeout: 60_000 }).toContain("Shop Process");

  let dialog = await openPrinterSettings(page);
  await dialog.getByRole("button", { name: "Delete", exact: true }).click();
  const question = page.getByRole("dialog", { name: "Ares - Delete", exact: true });
  await expect(question).toBeVisible({ timeout: 30_000 });
  await expect(question).toContainText(
    "1 filament preset and 1 process preset are attached to this printer. Those presets would be deleted if the printer is deleted.",
  );
  await expect(question.getByRole("button", { name: "Delete", exact: true })).toBeVisible();
  await question.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(question).toHaveCount(0);
  await expect(combo("Printer preset")).toHaveAttribute("title", "Shop Printer");
  await dialog.locator("header button.close").first().click();

  dialog = await openPrinterSettings(page);
  await dialog.getByRole("button", { name: "Delete", exact: true }).click();
  await expect(question).toBeVisible({ timeout: 30_000 });
  await question.getByRole("button", { name: "Delete", exact: true }).click();
  await expect(question).toHaveCount(0, { timeout: 60_000 });
  await expect(combo("Printer preset")).not.toHaveAttribute("title", "Shop Printer", { timeout: 60_000 });
  await expect(combo("Printer preset")).toHaveAttribute("title", "MyKlipper 0.8 nozzle");
  await dialog.locator("header button.close").first().click();

  await combo("Printer preset").click();
  await page.getByRole("option", { name: "Bambu Lab P1S", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await savePrinter(page, "Shop Printer", true);
  await expect(combo("Printer preset")).toHaveAttribute("title", "Shop Printer", { timeout: 60_000 });
  await expect.poll(() => presetNames(page, "Process preset"), { timeout: 60_000 }).toContain("Shared Child");
  const processes = await presetNames(page, "Process preset");
  expect(processes).toContain("Shared Process");
  expect(processes).not.toContain("Shop Process");
  const filaments = await presetNames(page, "Filament 1 preset");
  expect(filaments).not.toContain("Shop Filament");
});

test("deleting a copy of a system printer asks plainly and keeps its attached process", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openFixture(
    page,
    project(`${artifacts}copy.3mf`, () => {}),
  );
  const combo = (name: string) => page.getByRole("button", { name, exact: true });
  await combo("Printer preset").click();
  await page.getByRole("option", { name: "Bambu Lab P1S", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await savePrinter(page, "Copy Printer");
  await expect(combo("Printer preset")).toHaveAttribute("title", "Copy Printer", { timeout: 60_000 });
  await importPresets(page, [
    importedPreset(
      `${artifacts}copy-process.json`,
      processPreset("Copy Process", ["Copy Printer"], "0.20mm Standard @BBL X1C"),
    ),
  ]);
  await expect.poll(() => presetNames(page, "Process preset"), { timeout: 60_000 }).toContain("Copy Process");
  let dialog = await openPrinterSettings(page);
  await dialog.getByRole("button", { name: "Delete", exact: true }).click();
  const question = page.getByRole("dialog", { name: "Delete Preset", exact: true });
  await expect(question).toBeVisible({ timeout: 30_000 });
  await expect(question).toContainText("Are you sure you want to delete the selected preset?");
  await expect(question.getByRole("button", { name: "Delete", exact: true })).toHaveCount(0);
  await question.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(combo("Printer preset")).toHaveAttribute("title", "Bambu Lab P1S 0.4 nozzle", { timeout: 60_000 });
  await dialog.locator("header button.close").first().click();

  await savePrinter(page, "Copy Printer");
  await expect(combo("Printer preset")).toHaveAttribute("title", "Copy Printer", { timeout: 60_000 });
  await expect.poll(() => presetNames(page, "Process preset"), { timeout: 60_000 }).toContain("Copy Process");
  dialog = await openPrinterSettings(page);
  await expect(dialog).toBeVisible();
});

test("deleting a printer from which another inherits shows an error and deletes nothing", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openFixture(
    page,
    project(`${artifacts}inherits.3mf`, () => {}),
  );
  const combo = (name: string) => page.getByRole("button", { name, exact: true });
  await combo("Printer preset").click();
  await page.getByRole("option", { name: "Bambu Lab P1S", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await savePrinter(page, "Parent Printer", true);
  await expect(combo("Printer preset")).toHaveAttribute("title", "Parent Printer", { timeout: 60_000 });
  await savePrinter(page, "Child Printer");
  await expect(combo("Printer preset")).toHaveAttribute("title", "Child Printer", { timeout: 60_000 });
  await combo("Printer preset").click();
  await page.getByRole("option", { name: "Parent Printer", exact: true }).click();
  await expect(combo("Printer preset")).toHaveAttribute("title", "Parent Printer", { timeout: 60_000 });
  const dialog = await openPrinterSettings(page);
  await dialog.getByRole("button", { name: "Delete", exact: true }).click();
  const error = page.getByRole("dialog", { name: "Delete Preset", exact: true });
  await expect(error).toBeVisible({ timeout: 30_000 });
  await expect(error).toContainText("Presets inherited by other presets cannot be deleted!");
  await expect(error).toContainText(" - Child Printer");
  await expect(error.getByRole("button", { name: "Yes", exact: true })).toHaveCount(0);
  await error.getByRole("button", { name: "OK", exact: true }).click();
  await dialog.locator("header button.close").first().click();
  await expect(combo("Printer preset")).toHaveAttribute("title", "Parent Printer");
  const printers = await presetNames(page, "Printer preset");
  expect(printers).toContain("Parent Printer");
  expect(printers).toContain("Child Printer");
});

test("saving an own preset after the wizard installs another vendor uses the new loaded bundle", async ({ page }) => {
  mkdirSync(artifacts, { recursive: true });
  await developerConfig(page);
  await openFixture(
    page,
    project(`${artifacts}vendor.3mf`, () => {}),
  );
  const printer = page.getByRole("button", { name: "Printer preset", exact: true });
  await printer.click();
  await page.getByRole("option", { name: "Bambu Lab P1S", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await savePrinter(page, "Own Printer");
  await expect(printer).toHaveAttribute("title", "Own Printer", { timeout: 60_000 });

  await printer.click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("button", { name: "Qidi", exact: true }).click();
  await wizard.getByRole("checkbox", { name: "Qidi X-Plus 5", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await printer.click();
  await page.getByRole("option", { name: "Qidi X-Plus 5", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect(printer).toHaveAttribute("title", /Qidi X-Plus 5/);
  await savePrinter(page, "Qidi Copy");
  await expect(printer).toHaveAttribute("title", "Qidi Copy", { timeout: 60_000 });
});

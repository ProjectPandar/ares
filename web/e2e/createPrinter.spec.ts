import { fileURLToPath } from "node:url";
import { readFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { addButton, mixedDialog, panel } from "./mixedFilamentProject";
import { choose } from "./presetSliceHelpers";

const fixture = `${fileURLToPath(new URL("../../", import.meta.url))}tests/parity/cube10.stl`;
const status = (page: Page) => page.getByTestId("status");

async function openProject(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Anycubic models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function openWizard(page: Page, action: string) {
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: action, exact: true }).click();
  const dialog = page.getByTestId("create-printer-dialog");
  await expect(dialog).toBeVisible();
  return dialog;
}

test("Create Printer refuses invalid input with the core messages", async ({ page }) => {
  test.setTimeout(240_000);
  await openProject(page);
  const dialog = await openWizard(page, "Create Printer");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  // CreatePresetsDialog.cpp:3389-3397: vendor and model are required.
  await expect(dialog.getByRole("alert")).toContainText(
    "You have not selected the vendor and model or input the custom vendor and model.",
  );
  await dialog.getByLabel("Printer Vendor", { exact: true }).selectOption("Creality");
  await dialog.getByLabel("Printer Model", { exact: true }).selectOption("Creality K1");
  await dialog.getByLabel("Bed Size X").fill("0");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  // CreatePresetsDialog.cpp:3323-3327: bed size/origin check.
  await expect(dialog.getByRole("alert")).toContainText("Please check bed printable shape and origin input.");
});

test("Create Printer adds filament, process and printer presets that slice with their names", async ({
  page,
}, info) => {
  test.setTimeout(300_000);
  await openProject(page);
  const dialog = await openWizard(page, "Create Printer");
  await dialog.getByLabel("Printer Vendor", { exact: true }).selectOption("Anycubic");
  await dialog.getByLabel("Printer Model", { exact: true }).selectOption("Anycubic Kobra 2 Max");
  await dialog.getByLabel("Nozzle Diameter", { exact: true }).selectOption("0.4");
  if (process.env.ARES_PRINTER_SCREENSHOT_DIR)
    await page.screenshot({ path: `${process.env.ARES_PRINTER_SCREENSHOT_DIR}/page1.png` });
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  const vendor = dialog.getByLabel("Printer Preset Vendor");
  await expect(vendor.locator("option")).not.toHaveCount(1, { timeout: 30_000 });
  await vendor.selectOption({ index: 1 });
  const model = dialog.getByLabel("Printer Preset Model");
  await expect(model.locator("option")).not.toHaveCount(1, { timeout: 30_000 });
  await model.selectOption({ index: 1 });
  await dialog.getByText("Create Based on Current Printer", { exact: true }).click();
  await expect(dialog.getByRole("group", { name: "Filament Preset Template" }).getByRole("checkbox")).not.toHaveCount(
    0,
    {
      timeout: 30_000,
    },
  );
  const filament = dialog.getByRole("group", { name: "Filament Preset Template" }).getByRole("checkbox").first();
  const filamentLabel = await filament.evaluate((el) => el.closest("label")?.textContent?.trim() ?? "");
  await filament.check();
  const processBox = dialog.getByRole("group", { name: "Process Preset Template" }).getByRole("checkbox").first();
  const processLabel = await processBox.evaluate((el) => el.closest("label")?.textContent?.trim() ?? "");
  await processBox.check();
  if (process.env.ARES_PRINTER_SCREENSHOT_DIR)
    await page.screenshot({ path: `${process.env.ARES_PRINTER_SCREENSHOT_DIR}/page2.png` });
  await dialog.getByRole("button", { name: "Create", exact: true }).click();
  const success = page.getByRole("dialog", { name: "Printer Created Successfully" });
  await expect(success).toBeVisible({ timeout: 60_000 });
  await expect(success).toContainText("Printer Created");
  await expect(success).toContainText("Please go to printer settings to edit your presets");
  if (process.env.ARES_PRINTER_SCREENSHOT_DIR)
    await page.screenshot({ path: `${process.env.ARES_PRINTER_SCREENSHOT_DIR}/success.png` });
  await success.getByRole("button", { name: "Cancel", exact: true }).click();

  const printerName = "Anycubic Anycubic Kobra 2 Max 0.4 nozzle";
  const newFilament = `${filamentLabel.split(" @")[0]} @${printerName}`;
  const newProcess = `${processLabel.split(" @")[0]} @${printerName}`;
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toContainText(printerName);
  await page.getByRole("button", { name: "Filament 1 preset", exact: true }).click();
  const filamentList = page.getByRole("listbox", { name: "Filament 1 preset", exact: true });
  await expect(filamentList.getByRole("option", { name: newFilament, exact: true })).toBeVisible({ timeout: 30_000 });
  await filamentList.getByRole("option", { name: newFilament, exact: true }).click();
  await expect(page.getByRole("button", { name: "Filament 1 preset", exact: true })).toContainText(newFilament);
  await page.getByRole("button", { name: "Process preset", exact: true }).click();
  const processList = page.getByRole("listbox", { name: "Process preset", exact: true });
  await expect(processList.getByRole("option", { name: newProcess, exact: true })).toBeVisible({ timeout: 30_000 });
  await processList.getByRole("option", { name: newProcess, exact: true }).click();
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 240_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code" }).click(),
  ]);
  const path = info.outputPath("create-printer.gcode");
  await download.saveAs(path);
  const gcode = readFileSync(path, "utf8");
  expect(gcode).toContain(`; printer_settings_id = ${printerName}\n`);
  expect(gcode).toContain(`; print_settings_id = ${newProcess}\n`);
  expect(gcode).toContain(`; filament_settings_id = "${newFilament}"\n`);
});

async function createFromWizard(page: Page, filamentIndex: number) {
  const dialog = await openWizard(page, "Create Printer");
  await dialog.getByLabel("Printer Vendor", { exact: true }).selectOption("Anycubic");
  await dialog.getByLabel("Printer Model", { exact: true }).selectOption("Anycubic Kobra 2 Max");
  await dialog.getByLabel("Nozzle Diameter", { exact: true }).selectOption("0.4");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  const vendor = dialog.getByLabel("Printer Preset Vendor");
  await expect(vendor.locator("option")).not.toHaveCount(1, { timeout: 30_000 });
  await vendor.selectOption({ index: 1 });
  const model = dialog.getByLabel("Printer Preset Model");
  await expect(model.locator("option")).not.toHaveCount(1, { timeout: 30_000 });
  await model.selectOption({ index: 1 });
  await dialog.getByText("Create Based on Current Printer", { exact: true }).click();
  const filamentBoxes = dialog.getByRole("group", { name: "Filament Preset Template" }).getByRole("checkbox");
  await expect(filamentBoxes.nth(filamentIndex)).toBeVisible({ timeout: 30_000 });
  const filamentLabel = await filamentBoxes
    .nth(filamentIndex)
    .evaluate((el) => el.closest("label")?.textContent?.trim() ?? "");
  await filamentBoxes.nth(filamentIndex).check();
  const processBox = dialog.getByRole("group", { name: "Process Preset Template" }).getByRole("checkbox").first();
  await processBox.check();
  await dialog.getByRole("button", { name: "Create", exact: true }).click();
  return { dialog, filamentLabel };
}

test("creating the same printer again asks, then overwrites", async ({ page }) => {
  test.setTimeout(300_000);
  await openProject(page);
  const success = page.getByRole("dialog", { name: "Printer Created Successfully" });
  await createFromWizard(page, 0);
  await expect(success).toBeVisible({ timeout: 60_000 });
  await success.getByRole("button", { name: "Cancel", exact: true }).click();
  const printerName = "Anycubic Anycubic Kobra 2 Max 0.4 nozzle";

  // Ask again: Cancel keeps the dialog with nothing changed.
  const second = await createFromWizard(page, 0);
  const question = second.dialog.getByRole("alertdialog", { name: "Create filament question" });
  await expect(question).toContainText("already has a preset with the same name");
  await question.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(second.dialog).toBeVisible();
  await expect(success).toHaveCount(0);

  // Again with Yes: the presets are really written again with another filament.
  const extra = second.dialog.getByRole("group", { name: "Filament Preset Template" }).getByRole("checkbox").nth(1);
  const extraLabel = await extra.evaluate((el) => el.closest("label")?.textContent?.trim() ?? "");
  await extra.check();
  await second.dialog.getByRole("button", { name: "Create", exact: true }).click();
  await expect(question).toContainText("already has a preset with the same name");
  await question.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(success).toBeVisible({ timeout: 60_000 });
  await success.getByRole("button", { name: "Cancel", exact: true }).click();
  const secondFilament = `${extraLabel.split(" @")[0]} @${printerName}`;
  await page.getByRole("button", { name: "Filament 1 preset", exact: true }).click();
  const list = page.getByRole("listbox", { name: "Filament 1 preset", exact: true });
  await expect(list.getByRole("option", { name: secondFilament, exact: true })).toBeVisible({ timeout: 30_000 });
  await page.keyboard.press("Escape");

  // Delete only the printer preset; filaments and processes stay.
  await page.evaluate((name) => {
    const key = "ares.machinePresets";
    const raw = JSON.parse(localStorage.getItem(key)!) as { documents: string[] };
    raw.documents = raw.documents.filter((text) => (JSON.parse(text) as { name?: string }).name !== name);
    localStorage.setItem(key, JSON.stringify(raw));
  }, printerName);
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });

  // Filament failure Yes, process failure Yes, success.
  await createFromWizard(page, 0);
  await expect(question).toContainText("Create filament presets failed. As follows:");
  await question.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(question).toContainText("Create process presets failed. As follows:");
  await question.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(success).toBeVisible({ timeout: 60_000 });
  await success.getByRole("button", { name: "Cancel", exact: true }).click();
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  const printers = page.getByRole("listbox", { name: "Printer preset", exact: true });
  await expect(printers.getByRole("option", { name: printerName, exact: true }).first()).toBeVisible({
    timeout: 30_000,
  });
  await page.keyboard.press("Escape");

  // Delete only the printer preset again; No at the process question leaves the dialog open and creates nothing.
  await page.evaluate((name) => {
    const key = "ares.machinePresets";
    const raw = JSON.parse(localStorage.getItem(key)!) as { documents: string[] };
    raw.documents = raw.documents.filter((text) => (JSON.parse(text) as { name?: string }).name !== name);
    localStorage.setItem(key, JSON.stringify(raw));
  }, printerName);
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  const fifth = await createFromWizard(page, 0);
  await expect(question).toContainText("Create filament presets failed. As follows:");
  await question.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(question).toContainText("Create process presets failed. As follows:");
  await question.getByRole("button", { name: "No", exact: true }).click();
  await expect(fifth.dialog).toBeVisible();
  await expect(success).toHaveCount(0);
  const created = await page.evaluate((name) => {
    const raw = JSON.parse(localStorage.getItem("ares.machinePresets") ?? '{"documents":[]}') as {
      documents: string[];
    };
    return raw.documents.some((text) => (JSON.parse(text) as { name?: string }).name === name);
  }, printerName);
  expect(created).toBe(false);
});

test("Create Printer accepts own vendor/model/nozzle and refuses blocked characters and spaces", async ({
  page,
}, info) => {
  test.setTimeout(300_000);
  await openProject(page);
  let dialog = await openWizard(page, "Create Printer");
  await dialog.getByLabel("Can't find my printer model").check();
  await dialog.getByLabel("Input Custom Vendor").fill("@");
  await dialog.getByLabel("Input Custom Model").fill("My Model");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText(
    "There may be escape characters in the custom printer vendor or model. Please delete and re-enter.",
  );
  await dialog.getByLabel("Input Custom Vendor").fill("   ");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText(
    "All inputs in the custom printer vendor or model are spaces. Please re-enter.",
  );
  await dialog.getByLabel("Input Custom Vendor").fill("My Vendor");
  await dialog.getByLabel("Input Custom Model").fill("My Model");
  await dialog.getByLabel("Can't find my nozzle diameter").check();
  await dialog.getByLabel("Input Custom Nozzle Diameter").fill("0.35");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  const vendor = dialog.getByLabel("Printer Preset Vendor");
  await expect(vendor.locator("option")).not.toHaveCount(1, { timeout: 30_000 });
  await vendor.selectOption({ index: 1 });
  const model = dialog.getByLabel("Printer Preset Model", { exact: true });
  await expect(model.locator("option")).not.toHaveCount(1, { timeout: 30_000 });
  await model.selectOption({ index: 1 });
  await dialog.getByText("Create Based on Current Printer", { exact: true }).click();
  const filamentBox = dialog.getByRole("group", { name: "Filament Preset Template" }).getByRole("checkbox").first();
  await expect(filamentBox).toBeVisible({ timeout: 30_000 });
  await filamentBox.check();
  await dialog.getByRole("group", { name: "Process Preset Template" }).getByRole("checkbox").first().check();
  await dialog.getByRole("button", { name: "Create", exact: true }).click();
  const success = page.getByRole("dialog", { name: "Printer Created Successfully" });
  await expect(success).toBeVisible({ timeout: 60_000 });
  await success.getByRole("button", { name: "Cancel", exact: true }).click();
  const printerName = "My Vendor My Model 0.35 nozzle";
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toContainText(printerName);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 240_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code" }).click(),
  ]);
  const path = info.outputPath("custom-printer.gcode");
  await download.saveAs(path);
  const gcode = readFileSync(path, "utf8");
  expect(gcode).toContain(`; printer_settings_id = ${printerName}\n`);
});

test("creating a printer keeps a mixed filament slot", async ({ page }) => {
  page.setDefaultTimeout(40_000);
  test.setTimeout(300_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await choose(page, "Printer preset", "System presets", "Bambu Lab X1 Carbon");
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("button", { name: "Add one filament", exact: true }).click();
  await choose(page, "Filament 2 preset", "Bambu", "Bambu PLA Matte @BBL X1C");
  await addButton(page).click();
  await mixedDialog(page, "Add Mixed Filament").getByRole("button", { name: "OK", exact: true }).click();
  await expect(panel(page)).toContainText("1 50% + 2 50%");
  const colour = (slot: number) =>
    page.getByTestId(`filament-swatch-${slot}`).evaluate((el) => getComputedStyle(el).backgroundColor);
  const [colour0, colour1] = [await colour(1), await colour(2)];

  const dialog = await openWizard(page, "Create Printer");
  await dialog.getByLabel("Printer Vendor", { exact: true }).selectOption("Bambulab");
  await dialog.getByLabel("Printer Model", { exact: true }).selectOption("Bambu Lab X1 Carbon");
  await dialog.getByLabel("Nozzle Diameter", { exact: true }).selectOption("0.4");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  const vendor = dialog.getByLabel("Printer Preset Vendor");
  await expect(vendor.locator("option")).not.toHaveCount(1, { timeout: 30_000 });
  await vendor.selectOption({ index: 1 });
  const model = dialog.getByLabel("Printer Preset Model", { exact: true });
  await expect(model.locator("option")).not.toHaveCount(1, { timeout: 30_000 });
  await model.selectOption({ index: 1 });
  await dialog.getByText("Create Based on Current Printer", { exact: true }).click();
  const filament = dialog.getByRole("group", { name: "Filament Preset Template" }).getByRole("checkbox").first();
  await expect(filament).toBeVisible({ timeout: 30_000 });
  await filament.check();
  await dialog.getByRole("group", { name: "Process Preset Template" }).getByRole("checkbox").first().check();
  await dialog.getByRole("button", { name: "Create", exact: true }).click();
  const success = page.getByRole("dialog", { name: "Printer Created Successfully" });
  await expect(success).toBeVisible({ timeout: 60_000 });
  await success.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(panel(page)).toContainText("1 50% + 2 50%");
  expect([await colour(1), await colour(2)]).toEqual([colour0, colour1]);
});

test("a failed storage write during a replacement keeps the old printer", async ({ page }) => {
  page.setDefaultTimeout(40_000);
  test.setTimeout(300_000);
  await openProject(page);
  const success = page.getByRole("dialog", { name: "Printer Created Successfully" });
  await createFromWizard(page, 0);
  await expect(success).toBeVisible({ timeout: 60_000 });
  await success.getByRole("button", { name: "Cancel", exact: true }).click();
  const before = await page.evaluate(() => ({
    printer: localStorage.getItem("ares.machinePresets"),
    filament: localStorage.getItem("ares.filamentPresets"),
    process: localStorage.getItem("ares.processPresets"),
    config: localStorage.getItem("ares.config"),
  }));
  const second = await createFromWizard(page, 0);
  await expect(second.dialog.getByRole("alertdialog", { name: "Create filament question" })).toBeVisible();
  await page.evaluate(() => {
    const original = Storage.prototype.setItem;
    let writes = 0;
    Storage.prototype.setItem = function (key: string, value: string) {
      if (key.startsWith("ares.") && ++writes >= 2) {
        throw new DOMException("quota", "QuotaExceededError");
      }
      return original.call(this, key, value);
    };
  });
  await second.dialog
    .getByRole("alertdialog", { name: "Create filament question" })
    .getByRole("button", { name: "Yes", exact: true })
    .click();
  await expect(second.dialog.getByRole("alert")).toContainText("quota");
  await expect(second.dialog).toBeVisible();
  await expect(success).toHaveCount(0);
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  const after = await page.evaluate(() => ({
    printer: localStorage.getItem("ares.machinePresets"),
    filament: localStorage.getItem("ares.filamentPresets"),
    process: localStorage.getItem("ares.processPresets"),
    config: localStorage.getItem("ares.config"),
  }));
  expect(after).toEqual(before);
});

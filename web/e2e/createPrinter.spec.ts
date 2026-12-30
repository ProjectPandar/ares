import { fileURLToPath } from "node:url";
import { readFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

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
  await dialog.getByRole("button", { name: "Next", exact: true }).click();
  // CreatePresetsDialog.cpp:3389-3397: vendor and model are required.
  await expect(dialog.getByRole("alert")).toContainText(
    "You have not selected the vendor and model or input the custom vendor and model.",
  );
  await dialog.getByLabel("Printer Vendor").selectOption("Creality");
  await dialog.getByLabel("Printer Model").selectOption("Creality K1");
  await dialog.getByLabel("Bed Size X").fill("0");
  await dialog.getByRole("button", { name: "Next", exact: true }).click();
  // CreatePresetsDialog.cpp:3323-3327: bed size/origin check.
  await expect(dialog.getByRole("alert")).toContainText("Please check bed printable shape and origin input.");
});

test("Create Printer adds filament, process and printer presets that slice with their names", async ({
  page,
}, info) => {
  test.setTimeout(300_000);
  await openProject(page);
  const dialog = await openWizard(page, "Create Printer");
  await dialog.getByLabel("Printer Vendor").selectOption("Anycubic");
  await dialog.getByLabel("Printer Model").selectOption("Anycubic Kobra 2 Max");
  await dialog.getByLabel("Nozzle Diameter").selectOption("0.4");
  if (process.env.ARES_PRINTER_SCREENSHOT_DIR)
    await page.screenshot({ path: `${process.env.ARES_PRINTER_SCREENSHOT_DIR}/page1.png` });
  await dialog.getByRole("button", { name: "Next", exact: true }).click();
  const base = dialog.getByLabel("Printer Preset");
  await expect(base.locator("option")).not.toHaveCount(0, { timeout: 30_000 });
  const optionNames = await base
    .locator("option")
    .evaluateAll((options) => options.map((o) => o.getAttribute("value") ?? ""));
  const preferred = optionNames.find((name) => name === "Anycubic Kobra 2 Max 0.4 nozzle") ?? optionNames[0];
  await base.selectOption(preferred);
  await dialog.getByText("Create Based on Current Printer", { exact: true }).click();
  await expect(dialog.getByRole("group", { name: "Filament Presets" }).getByRole("checkbox")).not.toHaveCount(0, {
    timeout: 30_000,
  });
  const filament = dialog.getByRole("group", { name: "Filament Presets" }).getByRole("checkbox").first();
  const filamentLabel = await filament.evaluate((el) => el.closest("label")?.textContent?.trim() ?? "");
  await filament.check();
  const processBox = dialog.getByRole("group", { name: "Process Presets" }).getByRole("checkbox").first();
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
  await success.getByRole("button", { name: "OK", exact: true }).click();

  const printerName = "Anycubic Anycubic Kobra 2 Max 0.4 nozzle";
  const newFilament = `${filamentLabel.split(" @")[0]} @${printerName}`;
  const newProcess = `${processLabel.split(" @")[0]} @${printerName}`;
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  const list = page.getByRole("listbox", { name: "Printer preset", exact: true });
  await expect(list.getByRole("option", { name: printerName, exact: true })).toBeVisible({ timeout: 30_000 });
  await list.getByRole("option", { name: printerName, exact: true }).click();
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toContainText(printerName);
  await page.getByRole("button", { name: "Filament 1 preset", exact: true }).click();
  const filamentList = page.getByRole("listbox", { name: "Filament 1 preset", exact: true });
  await expect(filamentList.getByRole("option", { name: newFilament, exact: true })).toBeVisible({ timeout: 30_000 });
  await filamentList.getByRole("option", { name: newFilament, exact: true }).click();
  await expect(page.getByRole("button", { name: "Filament 1 preset", exact: true })).toContainText(newFilament);
  await page.getByRole("button", { name: "Process preset", exact: true }).click();
  const processList = page.getByRole("listbox", { name: "Process preset", exact: true });
  if (await processList.getByRole("option", { name: newProcess, exact: true }).count()) {
    await processList.getByRole("option", { name: newProcess, exact: true }).click();
  } else {
    await page.keyboard.press("Escape");
  }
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

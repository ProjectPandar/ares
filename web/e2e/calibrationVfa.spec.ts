import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const cube = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));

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

async function openVfa(page: Page) {
  await page.getByRole("button", { name: "Calibration", exact: true }).click();
  const calibration = page.getByRole("menu", { name: "Calibration" });
  const item = calibration.getByRole("menuitem", { name: "VFA", exact: true });
  await expect(item).toBeEnabled();
  await item.click();
  const dialog = page.getByRole("dialog", { name: "VFA test" });
  await expect(dialog).toBeVisible();
  return dialog;
}

test("Calibration > VFA dialog matches VFA_Test_Dlg and prepares the tower", async ({ page }) => {
  test.setTimeout(180_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await installCreality(page);
  const dialog = await openVfa(page);
  await expect(dialog.getByRole("heading", { name: "VFA test" })).toBeVisible();
  await expect(dialog.getByRole("group", { name: "Settings" }).locator("label")).toHaveText([
    "Start speed: ",
    "End speed: ",
    "Step: ",
    "Auto-scale for nozzle",
    "Auto-adjust to max volumetric speed",
  ]);
  await expect(dialog.getByLabel("Start speed:")).toHaveValue("40");
  await expect(dialog.getByLabel("End speed:")).toHaveValue("200");
  await expect(dialog.getByLabel("Step:")).toHaveValue("10");
  await expect(dialog.getByLabel("Auto-scale for nozzle")).toBeChecked();
  await expect(dialog.getByLabel("Auto-adjust to max volumetric speed")).toBeChecked();
  await expect(dialog.getByText("mm/s", { exact: true })).toHaveCount(3);
  await expect(dialog.locator('label[title^="This model is designed"]')).toHaveAttribute(
    "title",
    /Turn scaling off only if you wish to print the reference model exactly as-is\.$/,
  );
  await expect(dialog.locator('label[title^="If the end speed"]')).toHaveAttribute(
    "title",
    /minimum layer height is not enough, lower the end speed instead\.$/,
  );
  await expect(dialog.getByRole("button", { name: "Wiki Guide" })).toHaveAttribute(
    "title",
    "Wiki Guide\nhttps://www.orcaslicer.com/wiki/vfa_calib",
  );

  await dialog.getByLabel("Start speed:").fill("10");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  const warning = dialog.getByRole("alertdialog", { name: "VFA test warning" });
  await expect(warning).toContainText(/Please input valid values:\s*start > 10\s*step >= 0\s*end > start \+ step/);
  await warning.getByRole("button", { name: "OK", exact: true }).click();
  await dialog.getByLabel("Start speed:").fill("40");
  await dialog.getByLabel("Step:").fill("0");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(warning).toBeVisible();
  await warning.getByRole("button", { name: "OK", exact: true }).click();
  await dialog.getByLabel("Step:").fill("20");
  await dialog.getByLabel("End speed:").fill("50");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(warning).toBeVisible();
  await warning.getByRole("button", { name: "OK", exact: true }).click();

  await dialog.getByLabel("End speed:").fill("120");
  await dialog.getByLabel("Step:").fill("10");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toBeHidden({ timeout: 60_000 });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 120_000 });
  await expect(page.locator(".titlebar-title")).toHaveText(/^\*?VFA test - Ares$/);
  await expect(page.getByTestId("object-list").getByRole("treeitem", { name: "vfa.drc" })).toBeVisible();
  await expect(page.getByTestId("process-edited")).toContainText("12 modified options");
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const filament = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await expect(filament.getByTestId("filament-edited")).toContainText("1 modified option");
  await filament.locator("button.close").first().click();
  await expect(filament).toHaveCount(0);
  await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  const printer = page.getByRole("dialog", { name: "Printer settings", exact: true });
  await expect(printer.getByTestId("printer-edited")).toContainText("1 modified option");
  await printer.locator("button.close").first().click();
  await expect(printer).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("Calibration > VFA auto-adjust lowers the layer height when a profile reaches the end speed", async ({ page }) => {
  test.setTimeout(180_000);
  await installCreality(page);
  const dialog = await openVfa(page);
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  const notice = dialog.getByRole("alertdialog", { name: "VFA test" });
  await expect(notice).toContainText(
    /The end speed \(200 mm\/s\) exceeds the filament's maximum volumetric speed \(12\.0 mm³\/s\) at the default layer height \(0\.20 mm\)\.\s*The layer height has been reduced to 0\.12 mm/,
  );
  await notice.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toBeHidden({ timeout: 60_000 });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 120_000 });
  await expect(page.locator(".titlebar-title")).toHaveText(/^\*?VFA test - Ares$/);
  await expect(page.getByTestId("process-edited")).toContainText("12 modified options");
});

test("Calibration > VFA auto-adjust lowers the end speed at the smallest profile layer height", async ({ page }) => {
  test.setTimeout(180_000);
  await installCreality(page);
  const dialog = await openVfa(page);
  await dialog.getByLabel("End speed:").fill("1000");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  const notice = dialog.getByRole("alertdialog", { name: "VFA test" });
  await expect(notice).toContainText(
    /Even at the smallest layer height used by this printer's profiles \(0\.12 mm\) the end speed \(1000 mm\/s\) exceeds the filament's maximum volumetric speed \(12\.0 mm³\/s\)\.\s*The layer height will be set to 0\.12 mm and the end speed lowered to 230 mm\/s\.\s*Continue\?/,
  );
  await notice.getByRole("button", { name: "No", exact: true }).click();
  await expect(notice).toHaveCount(0);
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(notice).toBeVisible();
  await notice.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(dialog).toBeHidden({ timeout: 60_000 });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 120_000 });
  await expect(page.locator(".titlebar-title")).toHaveText(/^\*?VFA test - Ares$/);
  await expect(page.getByTestId("process-edited")).toContainText("12 modified options");
});

test("Calibration > VFA warns with auto-adjust off or auto-scale off", async ({ page }) => {
  test.setTimeout(180_000);
  await installCreality(page);
  let dialog = await openVfa(page);
  await dialog.getByLabel("Auto-adjust to max volumetric speed").uncheck();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  let notice = dialog.getByRole("alertdialog", { name: "VFA test" });
  await expect(notice).toContainText('Enable "Auto-adjust" to fix this automatically, or continue anyway?');
  await notice.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(dialog).toBeHidden({ timeout: 60_000 });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 120_000 });
  await expect(page.locator(".titlebar-title")).toHaveText(/^\*?VFA test - Ares$/);
  await expect(page.getByTestId("process-edited")).toContainText("12 modified options");

  await page.reload();
  await installCreality(page);
  dialog = await openVfa(page);
  await dialog.getByLabel("Auto-scale for nozzle").uncheck();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  notice = dialog.getByRole("alertdialog", { name: "VFA test" });
  await expect(notice).toContainText(
    'Enable "Auto-scale for nozzle" and "Auto-adjust" to fix this automatically, or continue anyway?',
  );
  await notice.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(dialog).toBeHidden({ timeout: 60_000 });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 120_000 });
  await expect(page.locator(".titlebar-title")).toHaveText(/^\*?VFA test - Ares$/);
  await expect(page.getByTestId("process-edited")).toContainText("11 modified options");
});

test("Calibration > VFA warns when no compatible process layer height reaches the end speed", async ({ page }) => {
  test.setTimeout(180_000);
  await installCreality(page);
  await page.getByTestId("import-input").setInputFiles(cube);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" }).press("End");
  await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  const printer = page.getByRole("dialog", { name: "Printer settings", exact: true });
  await expect(printer).toBeVisible();
  await printer.getByRole("tab", { name: "Extruder", exact: true }).click();
  const field = printer.getByRole("textbox", { name: "min_layer_height", exact: true });
  await field.fill("0.30");
  await field.press("Enter");
  await printer.locator("button.close").first().click();
  await expect(printer).toHaveCount(0);

  const dialog = await openVfa(page);
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  const notice = dialog.getByRole("alertdialog", { name: "VFA test" });
  await expect(notice).toContainText(/Continue anyway\?/);
  await expect(notice).not.toContainText('Enable "Auto-adjust"');
  await notice.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(dialog).toBeHidden({ timeout: 60_000 });
  const save = page.getByRole("alertdialog", { name: "Ares - Save" });
  await expect(save).toBeVisible();
  await save.getByRole("button", { name: "No", exact: true }).click();
  const presetChanges = page.getByRole("dialog", { name: "Creating a new project", exact: true });
  await expect(presetChanges).toBeVisible();
  await presetChanges.getByRole("button", { name: "Transfer", exact: true }).click();
  await expect(presetChanges).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 120_000 });
  await expect(page.locator(".titlebar-title")).toHaveText(/^\*?VFA test - Ares$/);
  await expect(page.getByTestId("process-edited")).toContainText("12 modified options");
});

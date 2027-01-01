import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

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

async function openInputShaping(page: Page, label: string) {
  await page.getByRole("button", { name: "Calibration", exact: true }).click();
  const calibration = page.getByRole("menu", { name: "Calibration" });
  const inputShaping = calibration.getByRole("menuitem", { name: "Input Shaping", exact: true });
  await expect(inputShaping).toBeVisible();
  await inputShaping.click();
  const submenu = page.getByRole("menu", { name: "Input Shaping" });
  const item = submenu.getByRole("menuitem", { name: label, exact: true });
  await expect(item).toBeEnabled();
  await item.click();
}

test("Calibration > Input shaping frequency dialog matches Input_Shaping_Freq_Test_Dlg and prepares the tower", async ({
  page,
}) => {
  test.setTimeout(180_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await installCreality(page);
  await openInputShaping(page, "Input Shaping Frequency");
  const dialog = page.getByRole("dialog", { name: "Input shaping Frequency test" });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole("heading", { name: "Input shaping Frequency test" })).toBeVisible();
  await expect(dialog.getByRole("group", { name: "Test model" }).locator("label")).toHaveText([
    "Ringing Tower",
    "Fast Tower",
  ]);
  await expect(dialog.getByRole("radio", { name: "Ringing Tower", exact: true })).toBeChecked();
  await expect(dialog.getByRole("group", { name: "Input shaper type" }).locator("label")).toHaveText(["Default"]);
  await expect(dialog.getByText(/Marlin version => 2\.1\.2\s*Fixed-Time motion not yet implemented\./)).toBeVisible();
  await expect(dialog.getByText("X Start / End:")).toBeVisible();
  await expect(dialog.getByText("Y Start / End:")).toBeVisible();
  await expect(dialog.getByLabel("X start")).toHaveValue("15");
  await expect(dialog.getByLabel("X end")).toHaveValue("110");
  await expect(dialog.getByLabel("Y start")).toHaveValue("15");
  await expect(dialog.getByLabel("Y end")).toHaveValue("110");
  await expect(dialog.getByLabel("Damp: ")).toHaveValue("0.150");
  await expect(dialog.getByText(/Recommended: Set Damp to 0\./)).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Wiki Guide" })).toHaveAttribute(
    "title",
    "Wiki Guide\nhttps://www.orcaslicer.com/wiki/input_shaping_calib",
  );

  await dialog.getByLabel("X start").fill("120");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  const warning = dialog.getByRole("alertdialog", { name: "Input shaping Frequency test warning" });
  await expect(warning).toContainText(/Please input valid values:\s*\(0 < FreqStart < FreqEnd < 500\)/);
  await warning.getByRole("button", { name: "OK", exact: true }).click();
  await dialog.getByLabel("X start").fill("15");
  await dialog.getByLabel("Damp: ").fill("1");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(warning).toContainText("Please input a valid damping factor (0 < Damping/zeta factor <= 1)");
  await warning.getByRole("button", { name: "OK", exact: true }).click();
  await dialog.getByLabel("Damp: ").fill("0.15");

  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toBeHidden({ timeout: 60_000 });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 120_000 });
  await expect(page.locator(".titlebar-title")).toHaveText(/^\*?Input shaping Frequency test - Ares$/);
  await expect(page.getByTestId("object-list").getByRole("treeitem", { name: "ringing_tower.drc" })).toBeVisible();
  await expect(page.getByTestId("process-edited")).toContainText("17 modified options");
  await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  const printer = page.getByRole("dialog", { name: "Printer settings", exact: true });
  await expect(printer.getByTestId("printer-edited")).toContainText("4 modified options");
  await printer.locator("button.close").first().click();
  await expect(printer).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("Calibration > Input shaping damping dialog matches Input_Shaping_Damp_Test_Dlg and prepares the tower", async ({
  page,
}) => {
  test.setTimeout(180_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await installCreality(page);
  await openInputShaping(page, "Input Shaping Damping/zeta factor");
  const dialog = page.getByRole("dialog", { name: "Input shaping Damp test" });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole("heading", { name: "Input shaping Damp test" })).toBeVisible();
  await expect(dialog.getByText("Frequency X / Y:")).toBeVisible();
  await expect(dialog.getByLabel("Frequency X")).toHaveValue("30");
  await expect(dialog.getByLabel("Frequency Y")).toHaveValue("30");
  await expect(dialog.getByText("Damp (Start / End):")).toBeVisible();
  await expect(dialog.getByLabel("Damp start")).toHaveValue("0.000");
  await expect(dialog.getByLabel("Damp end")).toHaveValue("0.400");
  await expect(dialog.getByText("Note: Use previously calculated frequencies.")).toBeVisible();

  await dialog.getByLabel("Damp start").fill("0.5");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  const warning = dialog.getByRole("alertdialog", { name: "Input shaping Damp test warning" });
  await expect(warning).toContainText("Please input a valid damping factor (0 <= DampingStart < DampingEnd <= 1)");
  await warning.getByRole("button", { name: "OK", exact: true }).click();
  await dialog.getByLabel("Damp start").fill("0");
  await dialog.getByRole("radio", { name: "Fast Tower", exact: true }).check();

  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toBeHidden({ timeout: 60_000 });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 120_000 });
  await expect(page.locator(".titlebar-title")).toHaveText(/^\*?Input shaping Damping test - Ares$/);
  await expect(page.getByTestId("object-list").getByRole("treeitem", { name: "fast_tower_test.drc" })).toBeVisible();
  await expect(page.getByTestId("process-edited")).toContainText("16 modified options");
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const filament = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await expect(filament.getByTestId("filament-edited")).toContainText("6 modified options");
  await filament.locator("button.close").first().click();
  await expect(filament).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("Calibration > Input shaping reads the edited printer's G-code flavor", async ({ page }) => {
  test.setTimeout(180_000);
  const cube = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
  await installCreality(page);
  await page.getByTestId("import-input").setInputFiles(cube);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" }).press("End");
  await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  const printer = page.getByRole("dialog", { name: "Printer settings", exact: true });
  await expect(printer).toBeVisible();
  await printer.getByRole("tab", { name: "Basic information", exact: true }).click();
  await printer.getByRole("combobox", { name: "gcode_flavor", exact: true }).selectOption("klipper");
  await printer.locator("header button.close").first().click();
  await expect(printer).toHaveCount(0);

  await openInputShaping(page, "Input Shaping Frequency");
  const dialog = page.getByRole("dialog", { name: "Input shaping Frequency test" });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole("group", { name: "Input shaper type" }).locator("label")).toHaveText([
    "Default",
    "ZV",
    "MZV",
    "ZVD",
    "EI",
    "2HUMP_EI",
    "3HUMP_EI",
  ]);
  await expect(dialog.getByText("Klipper version => 0.9.0")).toBeVisible();
});

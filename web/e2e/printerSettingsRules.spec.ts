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

test("printer settings hide input shaping rows and gate jerk limits by junction deviation", async ({ page }) => {
  test.setTimeout(240_000);
  const cube = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
  await installCreality(page);
  await page.getByTestId("import-input").setInputFiles(cube);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" }).press("End");
  await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  const printer = page.getByRole("dialog", { name: "Printer settings", exact: true });
  await expect(printer).toBeVisible();
  await printer.getByRole("tab", { name: "Motion ability", exact: true }).click();
  await expect(printer.getByRole("combobox", { name: "input_shaping_type", exact: true })).toHaveCount(0);
  await expect(printer.getByLabel("input_shaping_emit", { exact: true })).toHaveCount(0);
  const jerk = printer.getByLabel("machine_max_jerk_x", { exact: true });
  await expect(jerk).toBeVisible();
  await expect(jerk).toBeEnabled();

  await printer.getByRole("tab", { name: "Basic information", exact: true }).click();
  await printer.getByRole("combobox", { name: "gcode_flavor", exact: true }).selectOption("marlin2");
  await printer.getByRole("tab", { name: "Motion ability", exact: true }).click();
  const junction = printer.getByLabel("machine_max_junction_deviation", { exact: true });
  await junction.fill("0.02");
  await junction.blur();
  await expect(jerk).toBeDisabled();
  await expect(jerk).toHaveAttribute(
    "title",
    /Jerk limits are unavailable while Marlin uses nonzero junction deviation\./,
  );
  await junction.fill("0");
  await junction.blur();
  await expect(jerk).toBeEnabled();
});

test("Firmware Retraction dialog answers Yes and No on the Extruder page", async ({ page }) => {
  test.setTimeout(240_000);
  const cube = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
  await installCreality(page);
  await page.getByTestId("import-input").setInputFiles(cube);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" }).press("End");
  await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  const printer = page.getByRole("dialog", { name: "Printer settings", exact: true });
  await expect(printer).toBeVisible();
  await printer.getByRole("tab", { name: "Basic information", exact: true }).click();
  const firmware = printer.getByLabel("use_firmware_retraction", { exact: true });
  await firmware.check();
  await printer.getByRole("tab", { name: "Extruder", exact: true }).click();
  const wipe = printer.getByLabel("wipe", { exact: true });
  await wipe.check();
  const before = printer.getByLabel("retract_before_wipe", { exact: true });
  await before.fill("50");
  await before.blur();
  const dialog = page.getByRole("dialog", { name: "Firmware Retraction" });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "No", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await printer.getByRole("tab", { name: "Basic information", exact: true }).click();
  await expect(firmware).not.toBeChecked();
  await firmware.check();
  await printer.getByRole("tab", { name: "Extruder", exact: true }).click();
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(wipe).not.toBeChecked();
  await expect(printer.getByLabel("retract_before_wipe", { exact: true })).toHaveValue("100");
});

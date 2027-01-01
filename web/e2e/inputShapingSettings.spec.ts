import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { slicePlate } from "./mixedFilamentProject";

const root = fileURLToPath(new URL("../../", import.meta.url));
const cube = `${root}tests/parity/cube10.stl`;
const artifacts = `${root}target/web-e2e/input-shaping-settings/`;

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

test("printer settings offer the flavor's shaper types and reset a disallowed type", async ({ page }) => {
  test.setTimeout(240_000);
  mkdirSync(artifacts, { recursive: true });
  await installCreality(page);
  await page.getByTestId("import-input").setInputFiles(cube);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" }).press("End");
  await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  const printer = page.getByRole("dialog", { name: "Printer settings", exact: true });
  await expect(printer).toBeVisible();
  await printer.getByRole("tab", { name: "Basic information", exact: true }).click();
  const flavor = printer.getByRole("combobox", { name: "gcode_flavor", exact: true });
  await expect(flavor).toBeVisible();
  await flavor.selectOption("reprapfirmware");
  await printer.getByRole("tab", { name: "Motion ability", exact: true }).click();
  await printer.getByLabel("emit_machine_limits_to_gcode", { exact: true }).check();
  await printer.getByLabel("input_shaping_emit", { exact: true }).check();
  const type = printer.getByRole("combobox", { name: "input_shaping_type", exact: true });
  await expect(type.locator("option")).toHaveText([
    "Default",
    "MZV",
    "ZVD",
    "ZVDD",
    "ZVDDD",
    "EI2",
    "EI3",
    "DAA",
    "Disable",
  ]);
  await type.selectOption("EI2");
  await expect(type).toHaveValue("EI2");

  await printer.getByRole("tab", { name: "Basic information", exact: true }).click();
  await flavor.selectOption("marlin2");
  await printer.getByRole("tab", { name: "Motion ability", exact: true }).click();
  await expect(type.locator("option")).toHaveText(["ZV", "Disable"]);
  await expect(type).toHaveValue("ZV");
  await printer.locator("header button.close").first().click();
  await expect(printer).toHaveCount(0);

  const gcode = await slicePlate(page, `${artifacts}settings.gcode`);
  expect(gcode).toMatch(/^; input_shaping_type = ZV$/m);
});

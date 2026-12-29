// Create Filament dialog: validation, custom vendor/type, printer selection, alias/overwrite
// prompt, success dialog and persistence in W1's user preset store.
import { fileURLToPath } from "node:url";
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
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
}

test("Create Filament validates inputs and saves cloned presets through W1 storage", async ({ page }) => {
  test.setTimeout(240_000);
  await openProject(page);
  await page.getByRole("button", { name: "Create Filament", exact: true }).click();
  const dialog = page.getByTestId("create-filament-dialog");
  await expect(dialog).toBeVisible();

  // Missing vendor/type/serial.
  await dialog.getByRole("button", { name: "Create", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("Vendor is not selected");
  await dialog.getByLabel("Vendor", { exact: true }).selectOption("Acme");
  await dialog.getByRole("button", { name: "Create", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("Filament type is not selected");

  // Custom vendor rules.
  await dialog.getByLabel("Can't find vendor I want").check();
  await dialog.getByLabel("Custom Vendor").fill("Bambu");
  await dialog.getByRole("button", { name: "Create", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText('"Bambu" or "Generic"');
  await dialog.getByLabel("Can't find vendor I want").uncheck();
  await dialog.getByLabel("Vendor", { exact: true }).selectOption("Acme");
  await dialog.getByLabel("Type", { exact: true }).selectOption("PLA");
  await dialog.getByLabel("Serial", { exact: true }).fill(" Pro ");
  await dialog.getByRole("button", { name: "Create", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("You have not selected a printer or preset yet");

  // Pick a base preset and one compatible printer row.
  const presetSelect = dialog.getByLabel("Filament Preset", { exact: true });
  await expect(presetSelect.locator("option")).not.toHaveCount(1, { timeout: 30_000 });
  await presetSelect.selectOption({ index: 1 });
  const printerCheck = dialog.getByRole("group", { name: "Printer presets" }).getByRole("checkbox").first();
  await printerCheck.check();
  await dialog.getByRole("button", { name: "Create", exact: true }).click();
  const success = page.getByRole("dialog", { name: "Filament Created Successfully" });
  await expect(success).toBeVisible({ timeout: 30_000 });
  await expect(success).toContainText("Filament Created");
  await expect(success).toContainText("nozzle temperature, hot bed temperature, and maximum volumetric speed");
  await success.getByRole("button", { name: "OK", exact: true }).click();
  await expect(success).toHaveCount(0);

  const documents = await page.evaluate(() =>
    (JSON.parse(localStorage.getItem("ares.filamentPresets")!) as { documents: string[] }).documents.map(
      (text) => JSON.parse(text) as Record<string, unknown>,
    ),
  );
  const created = documents.find((document) => String(document.name).startsWith("Acme PLA Pro @"));
  expect(created).toBeDefined();
  expect(created?.filament_vendor).toEqual(["Acme"]);
  expect(created?.filament_type).toEqual(["PLA"]);
  expect(created?.inherits).toBe("");
  expect(created?.compatible_printers).toHaveLength(1);
  // A new page reload restores the created preset from W1 storage.
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  const restored = await page.evaluate(() =>
    (JSON.parse(localStorage.getItem("ares.filamentPresets")!) as { documents: string[] }).documents.some((text) =>
      String((JSON.parse(text) as { name?: unknown }).name).startsWith("Acme PLA Pro @"),
    ),
  );
  expect(restored).toBe(true);
});

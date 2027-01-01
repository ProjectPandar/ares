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

async function loadCube(page: Page) {
  const cube = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
  await page.getByTestId("import-input").setInputFiles(cube);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function openCornering(page: Page) {
  await page.getByRole("button", { name: "Calibration", exact: true }).click();
  const calibration = page.getByRole("menu", { name: "Calibration" });
  const item = calibration.getByRole("menuitem", { name: "Cornering", exact: true });
  await expect(item).toBeEnabled();
  await item.click();
}

async function setFlavor(page: Page, flavor: string, junctionDeviation?: string) {
  await page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" }).press("End");
  await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  const printer = page.getByRole("dialog", { name: "Printer settings", exact: true });
  await expect(printer).toBeVisible();
  await printer.getByRole("tab", { name: "Basic information", exact: true }).click();
  await printer.getByRole("combobox", { name: "gcode_flavor", exact: true }).selectOption(flavor);
  if (junctionDeviation !== undefined) {
    await printer.getByRole("tab", { name: "Motion ability", exact: true }).click();
    const field = printer.getByLabel("machine_max_junction_deviation", { exact: true });
    await field.fill(junctionDeviation);
    await field.blur();
  }
  await printer.locator("header button.close").first().click();
  await expect(printer).toHaveCount(0);
}

test("Calibration > Cornering dialog matches Cornering_Test_Dlg and prepares SCV-V2", async ({ page }) => {
  test.setTimeout(180_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await installCreality(page);
  await loadCube(page);
  await setFlavor(page, "klipper");
  await openCornering(page);
  const dialog = page.getByRole("dialog", { name: "Cornering test" });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole("heading", { name: "Cornering test" })).toBeVisible();
  await expect(dialog.getByRole("group", { name: "Test model" }).locator("label")).toHaveText([
    "Ringing Tower",
    "Fast Tower",
    "SCV-V2",
  ]);
  await expect(dialog.getByRole("radio", { name: "Ringing Tower", exact: true })).toBeChecked();
  await expect(dialog.getByText("Cornering settings")).toBeVisible();
  await expect(dialog.getByLabel("Start: ")).toHaveValue("1.000");
  await expect(dialog.getByLabel("End: ")).toHaveValue("15.000");
  await expect(dialog.getByText("mm/s")).toHaveCount(2);
  await expect(dialog.getByText("Note: Lower values = sharper corners but slower speeds.")).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Wiki Guide" })).toHaveAttribute(
    "title",
    "Wiki Guide\nhttps://www.orcaslicer.com/wiki/cornering_calib",
  );

  await dialog.getByLabel("Start: ").fill("20");
  await dialog.getByLabel("End: ").fill("15");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  const warning = dialog.getByRole("alertdialog", { name: "Cornering test warning" });
  await expect(warning).toContainText("Please input valid values:\n(0 <= Cornering <= 100.000)");
  await warning.getByRole("button", { name: "OK", exact: true }).click();

  await dialog.getByRole("radio", { name: "SCV-V2", exact: true }).check();
  await dialog.getByLabel("Start: ").fill("1");
  await dialog.getByLabel("End: ").fill("25");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(warning).toContainText("NOTE: High values may cause Layer shift (>20.000)");
  await warning.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toBeHidden({ timeout: 60_000 });
  const save = page.getByRole("alertdialog", { name: "Ares - Save" });
  await expect
    .poll(
      async () => (await save.isVisible()) || (await page.getByTestId("status").textContent()) === "Ready to slice",
      {
        timeout: 60_000,
      },
    )
    .toBe(true);
  if (await save.isVisible()) await save.getByRole("button", { name: "No", exact: true }).click();
  const presetChanges = page.getByRole("dialog", { name: "Creating a new project", exact: true });
  await expect(presetChanges).toBeVisible({ timeout: 30_000 });
  await presetChanges.getByRole("button", { name: "Discard", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 120_000 });
  await expect(page.locator(".titlebar-title")).toHaveText(/^\*?Cornering test - Ares$/);
  await expect(page.getByTestId("object-list").getByRole("treeitem", { name: "SCV-V2.drc" })).toBeVisible();
  expect(errors).toEqual([]);
});

test("Calibration > Cornering notes follow the edited printer flavor and junction deviation", async ({ page }) => {
  test.setTimeout(180_000);
  await installCreality(page);
  await loadCube(page);
  await setFlavor(page, "marlin2", "0.02");
  await openCornering(page);
  const dialog = page.getByRole("dialog", { name: "Cornering test" });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel("Start: ")).toHaveValue("0.000");
  await expect(dialog.getByLabel("End: ")).toHaveValue("0.250");
  await expect(dialog.getByText("mm", { exact: true })).toHaveCount(2);
  await expect(dialog.getByText(/Marlin 2 Junction Deviation detected:\s*To test Classic Jerk/)).toBeVisible();
  await dialog.locator("header button.close").first().click();
  await expect(dialog).toHaveCount(0);

  await setFlavor(page, "reprapfirmware");
  await openCornering(page);
  const rrf = page.getByRole("dialog", { name: "Cornering test" });
  await expect(rrf).toBeVisible();
  await expect(rrf.getByLabel("Start: ")).toHaveValue("1.000");
  await expect(rrf.getByLabel("End: ")).toHaveValue("15.000");
  await expect(rrf.getByText(/RepRap detected: Jerk in mm\/s\./)).toBeVisible();
});

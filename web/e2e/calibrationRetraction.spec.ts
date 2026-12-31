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

test("Calibration > Retraction dialog matches Retraction_Test_Dlg and prepares the tower", async ({ page }) => {
  test.setTimeout(180_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await installCreality(page);
  await page.getByRole("button", { name: "Calibration", exact: true }).click();
  const calibration = page.getByRole("menu", { name: "Calibration" });
  const item = calibration.getByRole("menuitem", { name: "Retraction", exact: true });
  await expect(item).toBeEnabled();
  await item.click();

  const dialog = page.getByRole("dialog", { name: "Retraction" });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole("heading", { name: "Retraction" })).toBeVisible();
  await expect(dialog.getByRole("group", { name: "Settings" }).locator("label")).toHaveText([
    "Start retraction length: ",
    "End retraction length: ",
    "Step: ",
  ]);
  await expect(dialog.getByLabel("Start retraction length:")).toHaveValue("0");
  await expect(dialog.getByLabel("End retraction length:")).toHaveValue("2");
  await expect(dialog.getByLabel("Step:")).toHaveValue("0.1");
  await expect(dialog.getByRole("button", { name: "Wiki Guide" })).toHaveAttribute(
    "title",
    "Wiki Guide\nhttps://www.orcaslicer.com/wiki/retraction_calib",
  );

  await dialog.getByLabel("Start retraction length:").fill("-0.1");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  const warning = dialog.getByRole("alertdialog", { name: "Retraction warning" });
  await expect(warning).toContainText(/Please input valid values:\s*start > 0\s*step >= 0\s*end > start \+ step/);
  await warning.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toBeVisible();
  await dialog.getByLabel("Start retraction length:").fill("0");

  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toBeHidden({ timeout: 60_000 });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 120_000 });
  await expect(page.locator(".titlebar-title")).toHaveText(/^\*?Retraction - Ares$/);
  await expect(page.getByTestId("object-list").getByRole("treeitem", { name: "retraction_tower.drc" })).toBeVisible();
  await expect(page.getByTestId("process-edited")).toContainText("3 modified options");
  await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  const printer = page.getByRole("dialog", { name: "Printer settings", exact: true });
  await expect(printer.getByTestId("printer-edited")).toContainText("2 modified options");
  await printer.locator("button.close").first().click();
  await expect(printer).toHaveCount(0);
  expect(errors).toEqual([]);
});

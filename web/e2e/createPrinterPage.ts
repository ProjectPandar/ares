import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";

const fixture = `${fileURLToPath(new URL("../../", import.meta.url))}tests/parity/cube10.stl`;
const status = (page: Page) => page.getByTestId("status");

export async function openProject(page: Page) {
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

export async function openWizard(page: Page, action: string) {
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: action, exact: true }).click();
  const dialog = page.getByTestId("create-printer-dialog");
  await expect(dialog).toBeVisible();
  return dialog;
}

export async function fillFirstPage(dialog: import("@playwright/test").Locator) {
  await dialog.getByLabel("Printer Vendor", { exact: true }).selectOption("Anycubic");
  await dialog.getByLabel("Printer Model", { exact: true }).selectOption("Anycubic Kobra 2 Max");
  await dialog.getByLabel("Nozzle Diameter", { exact: true }).selectOption("0.4");
}

export async function finishWizard(page: Page, dialog: import("@playwright/test").Locator, filamentIndex: number) {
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

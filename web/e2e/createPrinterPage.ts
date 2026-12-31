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

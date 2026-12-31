import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { installPrinters } from "./saveProjectSupport";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const BRIM = `${repositoryRoot}tests/parity/type1-generated-footprint/brim-off.3mf`;
const PUBLISHED = `${repositoryRoot}tests/parity/published-window/mixed.published.3mf`;

const status = (page: Page) => page.getByTestId("status");
const dialog = (page: Page) => page.getByRole("dialog", { name: "Publish 3MF..." });
const checkbox = (page: Page, name: string) => dialog(page).getByRole("checkbox", { name, exact: true });

async function openDialog(page: Page) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "Publish 3MF…", exact: true }).click();
  await expect(dialog(page)).toBeVisible();
}

async function openFile(page: Page, fixture: string) {
  await installPrinters(page, "Bambu Lab X1 Carbon");
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
}

test("OK remembers the selection when the dialog is opened again in the session", async ({ page }) => {
  test.setTimeout(180_000);
  await openFile(page, BRIM);
  await openDialog(page);
  await dialog(page).getByRole("tab", { name: "Process", exact: true }).click();
  await dialog(page).getByRole("tab", { name: "Quality", exact: true }).click();
  await checkbox(page, "Layer height").uncheck();
  await dialog(page).getByRole("tab", { name: "Filament", exact: true }).click();
  await checkbox(page, "Enable").check();
  await checkbox(page, "Color").check();
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    dialog(page).getByRole("button", { name: "OK", exact: true }).click(),
  ]);
  expect(download.suggestedFilename()).toBe("brim-off.published.3mf");
  await openDialog(page);
  await dialog(page).getByRole("tab", { name: "Process", exact: true }).click();
  await dialog(page).getByRole("tab", { name: "Quality", exact: true }).click();
  await expect(checkbox(page, "Layer height")).not.toBeChecked();
  await dialog(page).getByRole("tab", { name: "Filament", exact: true }).click();
  await expect(checkbox(page, "Enable")).toBeChecked();
  await expect(checkbox(page, "Color")).toBeChecked();
});

test("a reopened published project seeds the dialog from its pending selection", async ({ page }) => {
  test.setTimeout(180_000);
  await openFile(page, PUBLISHED);
  await openDialog(page);
  await dialog(page).getByRole("tab", { name: "Process", exact: true }).click();
  await dialog(page).getByRole("tab", { name: "Quality", exact: true }).click();
  await expect(checkbox(page, "Layer height")).toBeChecked();
  await dialog(page).getByRole("tab", { name: "Filament", exact: true }).click();
  await dialog(page).getByRole("tab", { name: "Bambu PLA Basic", exact: true }).first().click();
  await expect(checkbox(page, "Enable")).toBeChecked();
  await expect(checkbox(page, "Full Publish")).toBeChecked();
  await dialog(page).getByRole("tab", { name: "1 (50%) + 2 (50%)", exact: true }).click();
  await expect(checkbox(page, "Enable")).toBeChecked();
});

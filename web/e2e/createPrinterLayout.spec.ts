import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { openProject, openWizard, fillFirstPage } from "./createPrinterPage";

const dir = fileURLToPath(new URL("../../target/web-e2e/create-printer/", import.meta.url));

async function shot(page: import("@playwright/test").Page, name: string) {
  const dialog = page.getByTestId("create-printer-dialog");
  await expect(dialog).toBeVisible();
  const outside = await dialog.evaluate((node) => {
    const right = node.getBoundingClientRect().right;
    return [...node.querySelectorAll("input, select, button, span")]
      .filter((child) => child.getBoundingClientRect().right > right)
      .map((child) => child.getAttribute("aria-label") ?? child.textContent);
  });
  expect(outside, name).toEqual([]);
  await dialog.screenshot({ path: `${dir}/${name}.png` });
}

test("page1-create-printer", async ({ page }) => {
  await openProject(page);
  const dialog = await openWizard(page, "Create Printer");
  await dialog.getByLabel("Printer Vendor", { exact: true }).selectOption("Anycubic");
  await dialog.getByLabel("Printer Model", { exact: true }).selectOption("Anycubic Kobra 2 Max");
  await shot(page, "page1-create-printer");
});

test("page1-custom-vendor", async ({ page }) => {
  await openProject(page);
  const dialog = await openWizard(page, "Create Printer");
  await dialog.getByLabel("Can't find my printer model").check();
  await dialog.getByLabel("Input Custom Vendor").fill("My Vendor");
  await dialog.getByLabel("Input Custom Model").fill("My Model");
  await dialog.getByLabel("Can't find my nozzle diameter").check();
  await dialog.getByLabel("Input Custom Nozzle Diameter").fill("0.35");
  await shot(page, "page1-custom-vendor");
});

test("page1-create-nozzle", async ({ page }) => {
  await openProject(page);
  const dialog = await openWizard(page, "Create Printer");
  await dialog.getByRole("radio", { name: "Create Nozzle for Existing Printer" }).check();
  await shot(page, "page1-create-nozzle");
});

test("page1-bed-files", async ({ page }) => {
  await openProject(page);
  const dialog = await openWizard(page, "Create Printer");
  await dialog.getByLabel("Hot Bed STL", { exact: true }).setInputFiles({
    name: "A very long bed model file name that gets cut.stl",
    mimeType: "model/stl",
    buffer: Buffer.from("solid x\nendsolid x\n"),
  });
  await dialog.getByLabel("Hot Bed SVG", { exact: true }).setInputFiles({
    name: "a-long-logo-file-name-that-gets-cut.svg",
    mimeType: "image/svg+xml",
    buffer: Buffer.from('<svg xmlns="http://www.w3.org/2000/svg"/>'),
  });
  await expect(dialog.locator(".create-row").filter({ hasText: "Hot Bed STL" })).toContainText("A very long");
  await shot(page, "page1-bed-files");
});

test("page2-templates", async ({ page }) => {
  await openProject(page);
  let dialog = await openWizard(page, "Create Printer");
  await fillFirstPage(dialog);
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  const vendor = dialog.getByLabel("Printer Preset Vendor");
  await expect(vendor.locator("option")).not.toHaveCount(1, { timeout: 30_000 });
  await vendor.selectOption({ index: 1 });
  const model = dialog.getByLabel("Printer Preset Model", { exact: true });
  await expect(model.locator("option")).not.toHaveCount(1, { timeout: 30_000 });
  await model.selectOption({ index: 1 });
  await dialog.getByRole("radio", { name: "Create from Template" }).check();
  await expect(
    dialog.getByRole("group", { name: "Filament Preset Template" }).getByRole("checkbox").first(),
  ).toBeVisible({ timeout: 30_000 });
  await shot(page, "page2-templates");
});

test("page2-current-printer", async ({ page }) => {
  await openProject(page);
  const dialog = await openWizard(page, "Create Printer");
  await fillFirstPage(dialog);
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  const vendor = dialog.getByLabel("Printer Preset Vendor");
  await expect(vendor.locator("option")).not.toHaveCount(1, { timeout: 30_000 });
  await vendor.selectOption({ index: 1 });
  const model = dialog.getByLabel("Printer Preset Model", { exact: true });
  await expect(model.locator("option")).not.toHaveCount(1, { timeout: 30_000 });
  await model.selectOption({ index: 1 });
  await dialog.getByRole("radio", { name: "Create Based on Current Printer" }).check();
  await expect(
    dialog.getByRole("group", { name: "Filament Preset Template" }).getByRole("checkbox").first(),
  ).toBeVisible({ timeout: 30_000 });
  await shot(page, "page2-current-printer");
});

test("page1-narrow", async ({ page }) => {
  await openProject(page);
  const dialog = await openWizard(page, "Create Printer");
  await page.setViewportSize({ width: 390, height: 900 });
  await dialog.getByLabel("Printer Vendor", { exact: true }).selectOption("Anycubic");
  await dialog.getByLabel("Printer Model", { exact: true }).selectOption("Anycubic Kobra 2 Max");
  await shot(page, "page1-narrow");
});

test("the dialog stays open when the window becomes narrow", async ({ page }) => {
  page.setDefaultTimeout(20_000);
  await openProject(page);
  const dialog = await openWizard(page, "Create Printer");
  await dialog.getByLabel("Printer Vendor", { exact: true }).selectOption("Anycubic");
  await dialog.getByLabel("Printer Model", { exact: true }).selectOption("Anycubic Kobra 2 Max");
  await page.setViewportSize({ width: 390, height: 900 });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel("Printer Vendor", { exact: true })).toHaveValue("Anycubic");
});

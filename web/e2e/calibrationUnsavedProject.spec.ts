import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const project = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));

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

const menu = (page: Page) => page.getByRole("button", { name: "Calibration", exact: true });
const temperature = (page: Page) => page.getByRole("dialog", { name: "Temperature calibration" });
const saveQuestion = (page: Page) => page.getByRole("alertdialog", { name: "Ares - Save" });

async function openTemperature(page: Page) {
  await menu(page).click();
  await page.getByRole("menu", { name: "Calibration" }).getByRole("menuitem", { name: "Temperature" }).click();
  const dialog = temperature(page);
  await expect(dialog).toBeVisible();
  return dialog;
}

async function loadMovedProject(page: Page) {
  await installCreality(page);
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  const positionX = page.getByRole("textbox", { name: "Position X", exact: true });
  await expect(positionX).toHaveValue("110.00");
  await positionX.fill("145.5");
  await positionX.press("Enter");
  await expect(positionX).toHaveValue("145.50");
  return positionX;
}

test("a calibration Cancel keeps the open project and its moved object", async ({ page }) => {
  test.setTimeout(120_000);
  const positionX = await loadMovedProject(page);
  const dialog = await openTemperature(page);
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toBeHidden({ timeout: 30_000 });
  const question = saveQuestion(page);
  await expect(question).toBeVisible();
  await question.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(question).toHaveCount(0);
  await expect(page.locator(".titlebar-title")).not.toContainText("Nozzle temperature test");
  await expect(positionX).toHaveValue("145.50");
  await expect(page.getByTestId("object-list").getByRole("treeitem", { name: "temperature_tower.drc" })).toHaveCount(0);
});

test("a calibration No discards the project and loads the tower", async ({ page }) => {
  test.setTimeout(120_000);
  await loadMovedProject(page);
  const dialog = await openTemperature(page);
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toBeHidden({ timeout: 30_000 });
  const question = saveQuestion(page);
  await expect(question).toBeVisible();
  await question.getByRole("button", { name: "No", exact: true }).click();
  await expect(question).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 120_000 });
  await expect(page.locator(".titlebar-title")).toContainText("Nozzle temperature test - Ares");
  await expect(page.getByTestId("object-list").getByRole("treeitem", { name: "temperature_tower.drc" })).toBeVisible();
});

test("an unchanged project starts a calibration without asking", async ({ page }) => {
  test.setTimeout(120_000);
  await installCreality(page);
  const dialog = await openTemperature(page);
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toBeHidden({ timeout: 30_000 });
  await expect(saveQuestion(page)).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 120_000 });
  await expect(page.locator(".titlebar-title")).toContainText("Nozzle temperature test - Ares");
});

import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const combo = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const storedConfig = (page: Page) =>
  page.evaluate(
    () =>
      JSON.parse(localStorage.getItem("ares.config")!) as {
        installedPrinters: Record<string, Record<string, string[]>>;
        installedFilaments: string[];
      },
  );
const prompt = (page: Page) => page.getByRole("dialog", { name: "Configuration package changed: unsaved changes" });

async function settled(page: Page) {
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
}

async function openModels(page: Page) {
  await combo(page, "Printer preset").click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)", exact: true }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await expect(wizard.getByRole("checkbox").first()).toBeVisible({ timeout: 30_000 });
  return wizard;
}

test("Printer Selection asks before applying printer changes with dirty presets", async ({ page }) => {
  test.setTimeout(240_000);
  await page.goto("/");
  await expect(combo(page, "Printer preset")).toHaveAttribute("title", "MyKlipper 0.4 nozzle", { timeout: 60_000 });
  await settled(page);
  const height = page.getByTestId("sidebar").getByRole("textbox", { name: "layer_height", exact: true });
  await height.fill("0.3");
  await height.press("Enter");
  await expect(height).toHaveValue("0.3");
  const wizard = await openModels(page);
  await wizard.getByRole("searchbox", { name: "Search printers" }).fill("a1 mini");
  await wizard.getByRole("checkbox", { name: "Bambu Lab A1 mini", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm", exact: true }).click();
  const dialog = prompt(page);
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText(
    "You have previously modified your settings.\nYou can discard the preset values you have modified, or choose to transfer the modified values to the new project",
  );
  await expect(dialog.getByRole("button", { name: "Transfer", exact: true })).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Discard", exact: true })).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Save", exact: true })).toBeVisible();
  await expect(dialog.getByText("Remember my choice.", { exact: true })).toHaveCount(0);
  await expect(dialog.getByRole("link", { name: "Wiki Guide", exact: true })).toHaveCount(0);
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(wizard).toBeVisible();
  expect((await storedConfig(page)).installedPrinters).toEqual({
    Custom: { "Generic Klipper Printer": ["0.2", "0.4", "0.6", "0.8"] },
  });
  await expect(height).toHaveValue("0.3");
  await wizard.getByRole("button", { name: "Confirm", exact: true }).click();
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Discard", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await settled(page);
  expect((await storedConfig(page)).installedPrinters.BBL).toEqual({
    "Bambu Lab A1 mini": ["0.2", "0.4", "0.6", "0.8"],
  });
});

test("Filament selection asks when the current filament is removed and Cancel keeps it", async ({ page }) => {
  test.setTimeout(240_000);
  await page.goto("/");
  await expect(combo(page, "Printer preset")).toHaveAttribute("title", "MyKlipper 0.4 nozzle", { timeout: 60_000 });
  await settled(page);
  const height = page.getByTestId("sidebar").getByRole("textbox", { name: "layer_height", exact: true });
  await height.fill("0.3");
  await height.press("Enter");
  await expect(height).toHaveValue("0.3");
  await page.getByRole("button", { name: "Set filaments to use", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Filament selection" });
  await expect(dialog.getByRole("group", { name: "Filaments" })).toBeVisible({ timeout: 60_000 });
  await dialog.getByRole("checkbox", { name: "Generic PLA", exact: true }).uncheck();
  await dialog.getByRole("button", { name: "Done", exact: true }).click();
  const ask = prompt(page);
  await expect(ask).toBeVisible();
  await ask.getByRole("button", { name: "Close", exact: true }).click();
  await expect(ask).toHaveCount(0);
  await expect(dialog).toBeVisible();
  expect((await storedConfig(page)).installedFilaments).toContain("Generic PLA @System");
  await dialog.getByRole("button", { name: "Done", exact: true }).click();
  await expect(ask).toBeVisible();
  await ask.getByRole("button", { name: "Discard", exact: true }).click();
  await expect(ask).toHaveCount(0);
  await expect(dialog).toHaveCount(0);
  expect((await storedConfig(page)).installedFilaments).not.toContain("Generic PLA @System");
});

test("no question when nothing is dirty", async ({ page }) => {
  test.setTimeout(180_000);
  await page.goto("/");
  await expect(combo(page, "Printer preset")).toHaveAttribute("title", "MyKlipper 0.4 nozzle", { timeout: 60_000 });
  await settled(page);
  const wizard = await openModels(page);
  await wizard.getByRole("searchbox", { name: "Search printers" }).fill("a1 mini");
  await wizard.getByRole("checkbox", { name: "Bambu Lab A1 mini", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm", exact: true }).click();
  await expect(prompt(page)).toHaveCount(0);
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await settled(page);
  expect((await storedConfig(page)).installedPrinters.BBL).toEqual({
    "Bambu Lab A1 mini": ["0.2", "0.4", "0.6", "0.8"],
  });
});

test("Transfer keeps selected preset values after the wizard applies", async ({ page }) => {
  test.setTimeout(240_000);
  await page.goto("/");
  await expect(combo(page, "Printer preset")).toHaveAttribute("title", "MyKlipper 0.4 nozzle", { timeout: 60_000 });
  await settled(page);
  const height = page.getByTestId("sidebar").getByRole("textbox", { name: "layer_height", exact: true });
  await height.fill("0.3");
  await height.press("Enter");
  await expect(height).toHaveValue("0.3");
  const wizard = await openModels(page);
  await wizard.getByRole("searchbox", { name: "Search printers" }).fill("a1 mini");
  await wizard.getByRole("checkbox", { name: "Bambu Lab A1 mini", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm", exact: true }).click();
  const dialog = prompt(page);
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Transfer", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await settled(page);
  await expect(page.getByTestId("sidebar").getByRole("textbox", { name: "layer_height", exact: true })).toHaveValue(
    "0.3",
  );
});

// Filament preset Dependencies page: `compatible_printers` (`Tab.cpp:5127-5145,
// 8593-8720`), its MultiChoiceDialog list, and saving the explicit printer list.
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const cube = `${repositoryRoot}tests/parity/cube10.stl`;
const status = (page: Page) => page.getByTestId("status");

async function installTwoPrinters(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  const all = wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true });
  if (await all.isChecked()) await all.uncheck();
  await wizard.getByRole("checkbox", { name: "Bambu Lab X1 Carbon", exact: true }).check();
  await wizard.getByRole("checkbox", { name: "Bambu Lab P1S", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
}

async function expertMode(page: Page) {
  const switcher = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await switcher.boundingBox())!;
  await switcher.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(switcher).toHaveAttribute("aria-valuetext", "Expert settings");
}

test("filament dependencies save selected printers and return to All", async ({ page }) => {
  test.setTimeout(120_000);
  await installTwoPrinters(page);
  await page.getByTestId("import-input").setInputFiles(cube);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
  await expertMode(page);
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("tab", { name: "Dependencies", exact: true }).click();
  const widget = dialog.locator('[data-option="compatible_printers"]');
  const all = widget.getByRole("checkbox", { name: "All", exact: true });
  const set = widget.getByRole("button", { name: "Set...", exact: true });
  const condition = dialog.locator('[data-option="compatible_printers_condition"]');
  if (!(await all.isChecked())) await all.check();
  await expect(all).toBeChecked();
  await expect(set).toBeDisabled();
  await expect(condition).toBeEnabled();
  await all.uncheck();
  await expect(set).toBeEnabled();
  await expect(condition).toBeDisabled();

  await set.click();
  const chooser = page.getByRole("dialog", { name: "Compatible printers", exact: true });
  await expect(chooser).toBeVisible();
  await expect(chooser.getByText("Select printers", { exact: true })).toBeVisible();
  const search = chooser.getByRole("searchbox");
  await search.fill("Bambu Lab X1 Carbon 0.4 nozzle");
  const first = chooser.getByRole("checkbox", { name: "Bambu Lab X1 Carbon 0.4 nozzle", exact: true });
  await expect(first).toBeVisible();
  await first.check();
  await search.fill("Bambu Lab P1S 0.4 nozzle");
  const second = chooser.getByRole("checkbox", { name: "Bambu Lab P1S 0.4 nozzle", exact: true });
  await expect(second).toBeVisible();
  await second.check();
  await search.fill("");
  await chooser.getByRole("button", { name: "OK", exact: true }).click();
  await expect(chooser).toHaveCount(0);
  await expect(all).not.toBeChecked();
  await expect(set).toBeEnabled();
  await expect(condition).toBeDisabled();

  await dialog.getByRole("button", { name: "Save As", exact: true }).click();
  const save = page.getByRole("dialog", { name: "Save preset", exact: true });
  await save.getByRole("textbox").fill("Dependency Filament");
  await expect(save.getByRole("button", { name: "OK", exact: true })).toBeEnabled();
  await save.getByRole("button", { name: "OK", exact: true }).click();
  await expect(save).toHaveCount(0, { timeout: 60_000 });
  const stored = await page.evaluate(() => {
    const record = JSON.parse(localStorage.getItem("ares.filamentPresets") ?? "{}") as { documents?: string[] };
    return (record.documents ?? []).map((text) => JSON.parse(text) as Record<string, unknown>);
  });
  const document = stored.find((entry) => entry.name === "Dependency Filament");
  expect(document?.compatible_printers).toEqual(["Bambu Lab P1S 0.4 nozzle", "Bambu Lab X1 Carbon 0.4 nozzle"]);

  await dialog.locator("button.close").first().click();
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const reopened = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await expect(reopened).toBeVisible();
  await reopened.getByRole("tab", { name: "Dependencies", exact: true }).click();
  const reopenedWidget = reopened.locator('[data-option="compatible_printers"]');
  const reopenedAll = reopenedWidget.getByRole("checkbox", { name: "All", exact: true });
  const reopenedSet = reopenedWidget.getByRole("button", { name: "Set...", exact: true });
  const reopenedCondition = reopened.locator('[data-option="compatible_printers_condition"]');
  await expect(reopenedAll).not.toBeChecked();
  await expect(reopenedSet).toBeEnabled();
  await expect(reopenedCondition).toBeDisabled();
  await reopenedAll.check();
  await expect(reopenedSet).toBeDisabled();
  await expect(reopenedCondition).toBeEnabled();

  await reopened.locator("button.close").first().click();
  await page.setViewportSize({ width: 390, height: 844 });
  await page.getByRole("button", { name: "Settings panel", exact: true }).click();
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const phoneSettings = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await expect(phoneSettings).toBeVisible();
  await phoneSettings.getByRole("tab", { name: "Dependencies", exact: true }).click();
  const phoneWidget = phoneSettings.locator('[data-option="compatible_printers"]');
  const phoneAll = phoneWidget.getByRole("checkbox", { name: "All", exact: true });
  if (await phoneAll.isChecked()) await phoneAll.uncheck();
  await phoneWidget.getByRole("button", { name: "Set...", exact: true }).click();
  const phoneDialog = page.getByRole("dialog", { name: "Compatible printers", exact: true });
  await expect(phoneDialog).toBeVisible();
  const optionBox = await phoneDialog
    .getByRole("checkbox", { name: "Bambu Lab X1 Carbon 0.4 nozzle", exact: true })
    .locator("xpath=ancestor::label")
    .boundingBox();
  expect(optionBox!.height).toBeGreaterThanOrEqual(44);
  const okBox = await phoneDialog.getByRole("button", { name: "OK", exact: true }).boundingBox();
  expect(okBox!.height).toBeGreaterThanOrEqual(44);
});

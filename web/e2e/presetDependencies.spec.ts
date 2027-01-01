// Filament preset Dependencies page: `compatible_printers` (`Tab.cpp:5127-5145,
// 8593-8720`), its MultiChoiceDialog list, and saving the explicit printer list.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { downloadProject } from "./saveProjectSupport";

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

test("filament dependencies save selected printers and return to All", async ({ page }, info) => {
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
  const set = widget.getByRole("button", { name: "Set …", exact: true });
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
  await search.fill("Bambu Lab A1 0.2 nozzle");
  const first = chooser.getByRole("checkbox", { name: "Bambu Lab A1 0.2 nozzle", exact: true });
  await expect(first).toBeVisible();
  await first.check();
  await search.fill("");
  await chooser.getByRole("button", { name: "OK", exact: true }).click();
  await expect(chooser).toHaveCount(0);
  await expect(all).not.toBeChecked();
  await expect(set).toBeEnabled();
  await expect(condition).toBeDisabled();
  await expect(widget).toHaveClass(/edited/);
  await expect(widget.getByRole("button", { name: "Revert compatible_printers", exact: true })).toBeVisible();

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
  expect(document?.compatible_printers).toEqual(["Bambu Lab A1 0.2 nozzle"]);

  await dialog.locator("button.close").first().click();
  const projectPath = info.outputPath("saved-project.3mf");
  await downloadProject(page, "Save Project as…", projectPath, "saved-project.3mf");
  const projectConfig = JSON.parse(
    strFromU8(unzipSync(readFileSync(projectPath))["Metadata/project_settings.config"]!),
  ) as Record<string, unknown>;
  expect((projectConfig.filament_settings_id as string[])[0]).toBe("Dependency Filament");
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const reopened = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await expect(reopened).toBeVisible();
  await reopened.getByRole("tab", { name: "Dependencies", exact: true }).click();
  const reopenedWidget = reopened.locator('[data-option="compatible_printers"]');
  const reopenedAll = reopenedWidget.getByRole("checkbox", { name: "All", exact: true });
  const reopenedSet = reopenedWidget.getByRole("button", { name: "Set …", exact: true });
  const reopenedCondition = reopened.locator('[data-option="compatible_printers_condition"]');
  await expect(reopenedAll).not.toBeChecked();
  await expect(reopenedSet).toBeEnabled();
  await expect(reopenedCondition).toBeDisabled();
  await reopenedAll.check();
  await expect(reopenedSet).toBeDisabled();
  await expect(reopenedCondition).toBeEnabled();
});

test("filter menu Select visible stores only the matching printers", async ({ page }) => {
  test.setTimeout(120_000);
  await installTwoPrinters(page);
  await page.getByTestId("import-input").setInputFiles(cube);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
  await expertMode(page);
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await dialog.getByRole("tab", { name: "Dependencies", exact: true }).click();
  const widget = dialog.locator('[data-option="compatible_printers"]');
  const all = widget.getByRole("checkbox", { name: "All", exact: true });
  if (!(await all.isChecked())) await all.check();
  await all.uncheck();
  await widget.getByRole("button", { name: "Set …", exact: true }).click();
  const chooser = page.getByRole("dialog", { name: "Compatible printers", exact: true });
  const search = chooser.getByRole("searchbox");
  await search.fill("P1S");
  await expect(chooser.getByRole("button", { name: "All", exact: true })).toHaveCount(0);
  await expect(chooser.getByRole("button", { name: "None", exact: true })).toHaveCount(0);
  await chooser.getByRole("button", { name: "Filter", exact: true }).click();
  const menu = chooser.getByRole("menu", { name: "Filter", exact: true });
  await expect(menu.getByRole("menuitem", { name: "Select All", exact: true })).toBeDisabled();
  await expect(menu.getByRole("menuitem", { name: "Deselect All", exact: true })).toBeDisabled();
  const selectVisible = menu.getByRole("menuitem", { name: "Select visible", exact: true });
  await expect(selectVisible).toBeEnabled();
  await selectVisible.click();
  await chooser.getByRole("button", { name: "OK", exact: true }).click();
  await expect(chooser).toHaveCount(0);
  await dialog.getByRole("button", { name: "Save As", exact: true }).click();
  const save = page.getByRole("dialog", { name: "Save preset", exact: true });
  await save.getByRole("textbox").fill("Filtered Filament");
  await save.getByRole("button", { name: "OK", exact: true }).click();
  await expect(save).toHaveCount(0, { timeout: 60_000 });
  const stored = await page.evaluate(() => {
    const record = JSON.parse(localStorage.getItem("ares.filamentPresets") ?? "{}") as { documents?: string[] };
    return (record.documents ?? []).map((text) => JSON.parse(text) as Record<string, unknown>);
  });
  const document = stored.find((entry) => entry.name === "Filtered Filament");
  const printers = document?.compatible_printers as string[];
  expect(printers.length).toBeGreaterThan(0);
  expect(printers.every((name) => name.startsWith("Bambu Lab P1S"))).toBe(true);
});

test("All is keyed by the filament preset and slot", async ({ page }) => {
  test.setTimeout(120_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(cube);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
  await expertMode(page);
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("tab", { name: "Dependencies", exact: true }).click();
  const all = dialog.locator('[data-option="compatible_printers"]').getByRole("checkbox", {
    name: "All",
    exact: true,
  });
  await expect(all).toBeChecked();
  await all.uncheck();
  await expect(all).not.toBeChecked();
  await page.evaluate(() => {
    const button = Array.from(document.querySelectorAll("button")).find(
      (element) => element.getAttribute("aria-label") === "Filament 1 preset",
    ) as HTMLElement | undefined;
    button?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
  });
  await page.waitForFunction(
    () =>
      Array.from(document.querySelectorAll('[role="option"]')).some(
        (option) => option.textContent?.trim() === "Generic PETG @System",
      ),
    undefined,
    { timeout: 5000 },
  );
  await page.evaluate(() => {
    const option = Array.from(document.querySelectorAll('[role="option"]')).find(
      (element) => element.textContent?.trim() === "Generic PETG @System",
    ) as HTMLElement | undefined;
    option?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
  });
  await expect(dialog.locator("header p")).toHaveText("Generic PETG @System");
  await expect(all).toBeChecked();
});

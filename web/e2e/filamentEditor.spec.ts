// Filament settings editor: edit a value, Save As a user preset, overwrite it, reopen it, slice
// with the edited value, then delete the user preset and fall back to a compatible filament.
import { mkdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifactRoot = `${repositoryRoot}target/web-e2e/filament-editor/`;
const fixture = `${repositoryRoot}tests/parity/cube10.stl`;
const status = (page: Page) => page.getByTestId("status");
const field = (page: Page, key: string) => page.locator(`[data-option="${key}"]`);

async function openProject(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function expertMode(page: Page) {
  const switcher = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await switcher.boundingBox())!;
  await switcher.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(switcher).toHaveAttribute("aria-valuetext", "Expert settings");
}

async function commit(page: Page, input: ReturnType<typeof field>, value: string) {
  await input.fill(value);
  await input.blur();
  await expect(input).toHaveValue(value);
}

test("filament editor saves, overwrites, slices and deletes a user filament preset", async ({ page }, info) => {
  test.setTimeout(300_000);
  mkdirSync(artifactRoot, { recursive: true });
  await openProject(page);
  await expertMode(page);
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("tab", { name: "Filament", exact: true }).click();

  const density = dialog.getByRole("textbox", { name: "filament_density", exact: true });
  await expect(density).toBeVisible();
  const original = await density.inputValue();
  await commit(page, density, "1.31");
  await expect(dialog.getByTestId("filament-edited")).toContainText("1 modified option");

  await dialog.getByRole("button", { name: "Save As", exact: true }).click();
  const save = page.getByRole("dialog", { name: "Save preset", exact: true });
  await save.getByRole("textbox").fill("Editor Filament");
  await expect(save.getByRole("button", { name: "OK", exact: true })).toBeEnabled();
  await save.getByRole("button", { name: "OK", exact: true }).click();
  await expect(save).toHaveCount(0, { timeout: 60_000 });
  await expect(page.getByRole("button", { name: "Filament 1 preset" })).toContainText("Editor Filament");
  await expect(dialog.getByTestId("filament-edited")).toContainText("0 modified options");

  // Reopen the saved preset: the edited value persisted in the user document.
  await dialog.locator("button.close").first().click();
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const reopened = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await reopened.getByRole("tab", { name: "Filament", exact: true }).click();
  await expect(reopened.getByRole("textbox", { name: "filament_density", exact: true })).toHaveValue("1.31");

  // Editing and saving under the same name overwrites the user preset.
  await commit(page, reopened.getByRole("textbox", { name: "filament_density", exact: true }), "1.27");
  await reopened.getByRole("button", { name: "Save As", exact: true }).click();
  const overwrite = page.getByRole("dialog", { name: "Save preset", exact: true });
  await overwrite.getByRole("textbox").fill("Editor Filament");
  await expect(overwrite.getByRole("button", { name: "OK", exact: true })).toBeEnabled();
  await overwrite.getByRole("button", { name: "OK", exact: true }).click();
  await expect(overwrite).toHaveCount(0);

  // Slice: the edited value is applied to the composed filament config.
  await reopened.locator("button.close").first().click();
  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 240_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  const gcodePath = info.outputPath("editor-slice.gcode");
  await download.saveAs(gcodePath);
  const gcode = readFileSync(gcodePath, "utf8");
  expect(gcode).toContain("; filament_density = 1.27");

  // Delete the user preset; the slot falls back to a compatible filament.
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const deleting = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await deleting.getByRole("button", { name: "Delete", exact: true }).click();
  const confirmDelete = page.getByRole("dialog", { name: "Delete Preset", exact: true });
  await expect(confirmDelete).toBeVisible();
  await confirmDelete.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(deleting.getByRole("button", { name: "Delete", exact: true })).toHaveCount(0);
  await deleting.locator("button.close").first().click();
  await expect(page.getByRole("button", { name: "Filament 1 preset" })).not.toContainText("Editor Filament");
  expect(original).not.toBe("1.31");
});

test("closing and reopening the filament settings keeps the draft edits", async ({ page }) => {
  test.setTimeout(120_000);
  await openProject(page);
  await expertMode(page);
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await dialog.getByRole("tab", { name: "Filament", exact: true }).click();
  const density = dialog.getByRole("textbox", { name: "filament_density", exact: true });
  await commit(page, density, "1.33");
  await dialog.locator("button.close").first().click();
  await expect(dialog).toHaveCount(0);
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const reopened = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await reopened.getByRole("tab", { name: "Filament", exact: true }).click();
  await expect(reopened.getByRole("textbox", { name: "filament_density", exact: true })).toHaveValue("1.33");
  await expect(reopened.getByTestId("filament-edited")).toContainText("1 modified option");
});

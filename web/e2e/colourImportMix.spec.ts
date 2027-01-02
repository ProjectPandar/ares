import { mkdirSync, readFileSync, rmSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { artifacts, file, importCase, importDialog, openPage, root, save } from "./colourImportHelpers";

type Settings = Record<string, string | string[]>;

function settingsOf(path: string): Settings {
  const entries = unzipSync(readFileSync(path));
  return JSON.parse(strFromU8(entries["Metadata/project_settings.config"]!)) as Settings;
}

function paintOf(path: string, objectName: string): string[] {
  const entries = unzipSync(readFileSync(path));
  const model = Object.keys(entries).find((name) => name.startsWith("3D/Objects/") && name.includes(objectName));
  expect(model, `model for ${objectName}`).toBeTruthy();
  return [...strFromU8(entries[model!]).matchAll(/paint_color="([^"]*)"/g)].map((match) => match[1]);
}

async function openProjectFile(page: Page, filename: string) {
  await openPage(page);
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(`${root}tests/parity/texture-import/${filename}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function chooseAutoMix(dialog: ReturnType<typeof importDialog>, mode: "CMYW" | "RYBW" = "CMYW") {
  await dialog.locator(".ti-automix-button").click();
  const menu = dialog.getByRole("menu");
  await menu.getByRole("menuitemradio", { name: `One-click ${mode} auto-mix`, exact: true }).click();
}

test.beforeAll(() => {
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
});

test("auto-mix on four colours and two filaments matches the original saved project", async ({ page }) => {
  test.setTimeout(240_000);
  await openProjectFile(page, "two_filaments.3mf");
  const dialog = await importCase(page, [file("four_colors.obj")]);
  await chooseAutoMix(dialog, "CMYW");
  const first = dialog.locator(".ti-target").first();
  await expect(first).toContainText("35%");
  await expect(first).toContainText("45%");
  await expect(first).toContainText("20%");
  await expect(
    dialog.getByRole("button", {
      name: "Reset filament mapping to the state before one-click mixing",
      exact: true,
    }),
  ).toBeVisible();
  await dialog.getByRole("button", { name: "Confirm", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const savedPath = await save(page, "four-automix");
  const saved = settingsOf(savedPath);
  const referencePath = `${root}tests/parity/texture-import/four_colors_automix.3mf`;
  const reference = settingsOf(referencePath);
  for (const key of [
    "filament_colour",
    "filament_is_mixed",
    "filament_mixed_components",
    "filament_mixed_sublayer_ratios",
  ]) {
    expect(saved[key], key).toEqual(reference[key]);
  }
  const savedPaint = paintOf(savedPath, "four_colors");
  const referencePaint = paintOf(referencePath, "four_colors");
  expect(savedPaint).toHaveLength(48);
  expect(savedPaint).toEqual(referencePaint);
});

test("Decompose Color adds one new mixed filament and the popup lists it", async ({ page }) => {
  test.setTimeout(180_000);
  await openProjectFile(page, "two_filaments.3mf");
  const dialog = await importCase(page, [file("four_colors.obj")]);
  await dialog.locator(".ti-target").first().click();
  const popup = dialog.getByRole("dialog", { name: "Filament Mapping", exact: true });
  await expect(popup.getByRole("heading", { name: "Project Physical Filaments", exact: true })).toBeVisible();
  await expect(popup.getByRole("heading", { name: "New Physical Filaments", exact: true })).toBeVisible();
  await expect(popup.getByRole("heading", { name: "New Mixed Filaments", exact: true })).toHaveCount(0);
  await popup.getByRole("button", { name: "Decompose Color", exact: true }).click();
  const decompose = dialog.getByRole("dialog", { name: "Decompose Color", exact: true });
  await expect(decompose).toBeVisible();
  await expect(decompose.getByText("Target Color", { exact: true })).toBeVisible();
  await expect(decompose.getByText("Select Color Decomposition", { exact: true })).toBeVisible();
  await expect(decompose.getByRole("checkbox", { name: "Material List", exact: true })).toBeChecked();
  await expect(decompose.getByRole("checkbox", { name: "CMYW", exact: true })).not.toBeChecked();
  const materialCard = decompose.locator(".ti-decompose-card.selected");
  await expect(materialCard.getByText("80%", { exact: true })).toBeVisible();
  await expect(materialCard.getByText("20%", { exact: true })).toBeVisible();
  await decompose.getByRole("button", { name: "OK", exact: true }).click();
  await expect(decompose).toHaveCount(0);
  await expect(dialog.locator(".ti-target").first()).toContainText("80%");
  await dialog.locator(".ti-target").first().click();
  const after = dialog.getByRole("dialog", { name: "Filament Mapping", exact: true });
  await expect(after.getByRole("heading", { name: "New Mixed Filaments", exact: true })).toBeVisible();
  const mixedRows = after.locator("section").filter({ hasText: "New Mixed Filaments" }).locator(".ti-popup-row");
  await expect(mixedRows).toHaveCount(1);
  await expect(mixedRows.first()).toContainText("80%");
  await expect(mixedRows.first()).toContainText("20%");
});

test("Cancel after auto-mix imports nothing and leaves no undo step", async ({ page }) => {
  test.setTimeout(120_000);
  await openPage(page);
  const dialog = await importCase(page, [file("vertex_colors.obj")]);
  await chooseAutoMix(dialog, "CMYW");
  await expect(dialog.locator(".ti-target").first()).toContainText("35%");
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByText("No objects", { exact: true })).toBeVisible();
  await expect(page.locator(".titlebar-title")).toHaveText("Ares");
  await page.keyboard.press("Control+z");
  await expect(page.getByText("No objects", { exact: true })).toBeVisible();
});

test("auto-mix at 32 filaments leaves the mapping and shows the limit warning", async ({ page }) => {
  test.setTimeout(180_000);
  await openProjectFile(page, "thirty_two_filaments.3mf");
  const dialog = await importCase(page, [file("four_colors.obj")]);
  const warning = dialog.getByText("The project supports up to 32 filaments. Extra filaments will be discarded.", {
    exact: true,
  });
  await expect(warning).toBeVisible();
  await chooseAutoMix(dialog, "CMYW");
  await expect(warning).toBeVisible();
  await expect(
    dialog.getByRole("button", {
      name: "Reset filament mapping to the state before one-click mixing",
      exact: true,
    }),
  ).toHaveCount(0);
  await dialog.getByRole("button", { name: "Confirm", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const savedPath = await save(page, "thirty-two-automix");
  const saved = settingsOf(savedPath);
  expect(saved.filament_is_mixed).toEqual(Array(32).fill("0"));
  expect(saved.filament_mixed_components).toEqual(Array(32).fill(""));
  expect(saved.filament_colour).toEqual(Array(32).fill("#0086D6"));
  const paint = paintOf(savedPath, "four_colors");
  expect(paint).toHaveLength(48);
  expect(new Set(paint).size).toBe(1);
});

test("auto-mix and + Add Material keep all controls reachable at 390 x 844", async ({ page }) => {
  test.setTimeout(120_000);
  await page.setViewportSize({ width: 390, height: 844 });
  await openPage(page);
  const dialog = await importCase(page, [file("vertex_colors.obj")]);
  await chooseAutoMix(dialog, "RYBW");
  await expect(dialog.getByRole("button", { name: "One-click RYBW auto-mix", exact: true })).toBeVisible();
  await dialog.locator(".ti-target").first().click();
  const popup = dialog.getByRole("dialog", { name: "Filament Mapping", exact: true });
  for (const action of ["Decompose Color", "+ Add Material"]) {
    const button = popup.getByRole("button", { name: action, exact: true });
    await button.scrollIntoViewIfNeeded();
    await expect(button).toBeVisible();
    const box = await button.boundingBox();
    expect(box!.height).toBeGreaterThanOrEqual(44);
  }
  await popup.getByRole("button", { name: "+ Add Material", exact: true }).click();
  const picker = page.getByRole("dialog", { name: "Color Picker", exact: true });
  await expect(picker).toBeVisible();
  await expect(picker.getByRole("checkbox", { name: "Gradient", exact: true })).toHaveCount(0);
  await expect(picker.getByRole("spinbutton", { name: "Opacity percent", exact: true })).toHaveCount(0);
  for (const name of ["OK", "Cancel"]) {
    const button = picker.getByRole("button", { name, exact: true });
    await expect(button).toBeVisible();
    const box = await button.boundingBox();
    expect(box!.height, `${name} height`).toBeGreaterThanOrEqual(44);
  }
  const hex = picker.getByRole("textbox", { name: "Hex color", exact: true });
  await expect(hex).toHaveValue("000000");
  await hex.fill("123456");
  await hex.press("Enter");
  await picker.getByRole("button", { name: "OK", exact: true }).click();
  await expect(picker).toHaveCount(0);
  await expect(dialog.locator(".ti-target").first().locator(".ti-numbered-swatch")).toHaveCSS(
    "background-color",
    "rgb(18, 52, 86)",
  );
});

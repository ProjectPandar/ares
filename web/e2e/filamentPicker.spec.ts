import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strFromU8, unzipSync } from "fflate";
import { expect, type Page } from "@playwright/test";
import { downloadProjectFile } from "./projectDownload";
import { PROJECT_CONFIG } from "./presetSelectOracle";
import { test } from "./failureDiagnostics";

const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));

async function installBambuPrinters(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
}

async function openProject(page: Page, path = fixture("texture-import/four_colors_automix.3mf")) {
  await installBambuPrinters(page);
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function saveSettings(page: Page, path: string) {
  await downloadProjectFile(page, path);
  return JSON.parse(strFromU8(unzipSync(readFileSync(path))[PROJECT_CONFIG])) as Record<string, unknown>;
}

function oracleSettings(path: string) {
  return JSON.parse(strFromU8(unzipSync(readFileSync(fixture(path)))[PROJECT_CONFIG])) as Record<string, unknown>;
}

// Mixed slots derive their swatch colour from the components; the picker writes the physical slots.
function pickerValue(value: unknown, key: string) {
  return (key === "filament_colour" || key === "filament_multi_colour") && Array.isArray(value)
    ? value.slice(0, 4)
    : value;
}

const COLOUR_KEYS = [
  "filament_colour",
  "filament_multi_colour",
  "filament_colour_type",
  "filament_is_mixed",
  "flush_volumes_matrix",
];

async function openOfficial(page: Page) {
  await page.getByTestId("filament-swatch-1").click();
  const dialog = page.getByRole("dialog", { name: "Select Filament", exact: true });
  await expect(dialog).toBeVisible({ timeout: 30_000 });
  return dialog;
}

test("the official filament picker writes white and gradient like OrcaSlicer 2.5.5", async ({ page }, info) => {
  test.setTimeout(240_000);
  await openProject(page);
  const swatch = page.getByTestId("filament-swatch-1");
  await expect(swatch).toHaveCSS("background-color", "rgb(0, 134, 214)");

  let dialog = await openOfficial(page);
  await expect(dialog.getByText("Cyan", { exact: true })).toBeVisible();
  await expect(dialog.getByText("(10603)", { exact: true })).toBeVisible();
  await expect(dialog.getByText("Bambu PLA Basic", { exact: true })).toBeVisible();
  const grid = dialog.locator(".filament-picker-grid button");
  await expect(grid).toHaveCount(38);
  const cyan = dialog.getByRole("button", { name: "Cyan", exact: true });
  await expect(cyan).toHaveAttribute("aria-pressed", "true");
  await dialog.getByRole("button", { name: "Jade White", exact: true }).click();
  await expect(dialog.getByText("Jade White", { exact: true })).toBeVisible();
  await expect(dialog.getByText("(10100)", { exact: true })).toBeVisible();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(swatch).toHaveCSS("background-color", "rgb(255, 255, 255)");
  const white = await saveSettings(page, info.outputPath("white.3mf"));
  const whiteOracle = oracleSettings("filament-colour-library/picker-white.3mf");
  for (const key of COLOUR_KEYS) expect(pickerValue(white[key], key), key).toEqual(pickerValue(whiteOracle[key], key));

  await openProject(page);
  dialog = await openOfficial(page);
  await dialog.getByRole("button", { name: "Arctic Whisper", exact: true }).click();
  await expect(dialog.getByText("Arctic Whisper", { exact: true })).toBeVisible();
  await expect(dialog.getByText("(10900)", { exact: true })).toBeVisible();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  const gradient = await saveSettings(page, info.outputPath("gradient.3mf"));
  const gradientOracle = oracleSettings("filament-colour-library/picker-gradient.3mf");
  for (const key of COLOUR_KEYS)
    expect(pickerValue(gradient[key], key), key).toEqual(pickerValue(gradientOracle[key], key));
});

test("+ More Colors opens the shared Color Picker and Cancel/unchanged write nothing", async ({ page }, info) => {
  test.setTimeout(240_000);
  await openProject(page);
  const original = await saveSettings(page, info.outputPath("original.3mf"));
  let dialog = await openOfficial(page);
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(await saveSettings(page, info.outputPath("cancelled.3mf"))).toEqual(original);

  dialog = await openOfficial(page);
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(await saveSettings(page, info.outputPath("unchanged.3mf"))).toEqual(original);

  dialog = await openOfficial(page);
  await dialog.getByRole("button", { name: "+ More Colors", exact: true }).click();
  let picker = page.getByRole("dialog", { name: "Color Picker", exact: true });
  await expect(picker).toBeVisible();
  await picker.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(picker).toHaveCount(0);
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "+ More Colors", exact: true }).click();
  picker = page.getByRole("dialog", { name: "Color Picker", exact: true });
  await picker.getByRole("button", { name: "OK", exact: true }).click();
  await expect(picker).toHaveCount(0);
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(await saveSettings(page, info.outputPath("more-unchanged.3mf"))).toEqual(original);

  dialog = await openOfficial(page);
  await dialog.getByRole("button", { name: "+ More Colors", exact: true }).click();
  picker = page.getByRole("dialog", { name: "Color Picker", exact: true });
  const hex = picker.getByRole("textbox", { name: "Hex color", exact: true });
  await expect(hex).toHaveValue("0086D6FF");
  await hex.fill("123456");
  await hex.press("Enter");
  await picker.getByRole("button", { name: "OK", exact: true }).click();
  await expect(picker).toHaveCount(0);
  await expect(dialog.getByText("#123456", { exact: true })).toBeVisible();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("filament-swatch-1")).toHaveCSS("background-color", "rgb(18, 52, 86)");
  const custom = await saveSettings(page, info.outputPath("custom.3mf"));
  expect((custom.filament_colour as string[]).slice(0, 4)).toEqual(["#123456", "#F4EE2A", "#FFFFFF", "#EC008C"]);
  expect((custom.filament_multi_colour as string[]).slice(0, 4)).toEqual(["#123456", "#F4EE2A", "#FFFFFF", "#EC008C"]);
  expect((custom.filament_colour_type as string[]).slice(0, 4)).toEqual(["1", "1", "1", "1"]);
});

test("at 320 and 390 px every official picker control is reachable with 44 px targets", async ({ page }) => {
  test.setTimeout(180_000);
  await openProject(page);
  await page.setViewportSize({ width: 320, height: 844 });
  await page.getByRole("button", { name: "Settings panel", exact: true }).click();
  for (const width of [320, 390]) {
    await page.setViewportSize({ width, height: 844 });
    const dialog = await openOfficial(page);
    const box = (await dialog.boundingBox())!;
    expect(box.x).toBeGreaterThanOrEqual(0);
    expect(box.y).toBeGreaterThanOrEqual(0);
    expect(box.x + box.width).toBeLessThanOrEqual(width);
    expect(box.y + box.height).toBeLessThanOrEqual(844);
    for (const button of await dialog.locator("button:visible").all()) {
      const target = (await button.boundingBox())!;
      expect(target.width, `${width}px ${await button.getAttribute("aria-label")} width`).toBeGreaterThanOrEqual(44);
      expect(target.height, `${width}px ${await button.getAttribute("aria-label")} height`).toBeGreaterThanOrEqual(44);
    }
    await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
    await expect(dialog).toHaveCount(0);
  }
});

import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { installPrinters } from "./saveProjectSupport";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const PROJECT = `${repositoryRoot}tests/parity/type1-generated-footprint/brim-off.3mf`;
const ORIGINAL = `${repositoryRoot}tests/parity/published-window/brim-off.published.3mf`;
const TWO_CATEGORIES = `${repositoryRoot}tests/parity/bbl-type1-tower/two-categories.3mf`;
const KEYS = [
  "orca_published",
  "orca_published_keys",
  "orca_published_material_keys",
  "orca_published_config",
  "orca_published_extruder_layout",
] as const;

const status = (page: Page) => page.getByTestId("status");
const fileMenu = (page: Page) => page.getByRole("menu", { name: "File", exact: true });
const dialog = (page: Page) => page.getByRole("dialog", { name: "Publish 3MF..." });

function decodeXml(value: string) {
  return value
    .replace(/&#x([0-9a-f]+);/gi, (_, hex) => String.fromCodePoint(Number.parseInt(hex, 16)))
    .replace(/&#(\d+);/g, (_, number) => String.fromCodePoint(Number.parseInt(number, 10)))
    .replaceAll("&quot;", '"')
    .replaceAll("&apos;", "'")
    .replaceAll("&lt;", "<")
    .replaceAll("&gt;", ">")
    .replaceAll("&amp;", "&");
}

function publishedMetadata(bytes: Uint8Array) {
  const model = strFromU8(unzipSync(bytes)["3D/3dmodel.model"]!);
  const metadata: Record<string, string> = {};
  for (const match of model.matchAll(/<metadata name="([^"]+)">([\s\S]*?)<\/metadata>/g)) {
    metadata[match[1]!] = decodeXml(match[2]!);
  }
  return metadata;
}

test("Publish 3MF follows the window: menu, shortcut, tabs, search, ticks and the downloaded file", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await installPrinters(page, "Bambu Lab X1 Carbon");
  await page.getByTestId("import-input").setInputFiles(PROJECT);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
  const layerHeight = page.getByRole("textbox", { name: "layer_height", exact: true });
  await layerHeight.fill("0.24");
  await layerHeight.press("Enter");
  await expect(layerHeight).toHaveValue("0.24");

  await page.getByRole("button", { name: "File", exact: true }).click();
  const labels = await fileMenu(page)
    .getByRole("menuitem")
    .evaluateAll((items) => items.map((item) => item.getAttribute("aria-label")));
  expect(labels.slice(labels.indexOf("Save Project as…"), labels.indexOf("Import") + 1)).toEqual([
    "Save Project as…",
    "Publish 3MF…",
    "Import",
  ]);
  const publish = fileMenu(page).getByRole("menuitem", { name: "Publish 3MF…", exact: true });
  await expect(publish).not.toHaveAttribute("aria-disabled", "true");
  await expect(publish).toHaveAttribute("title", "Export a 3MF file with the selected settings embedded");
  await publish.click();

  await expect(dialog(page)).toBeVisible();
  await expect(dialog(page)).toContainText("Select which settings to be published in the 3MF file");
  const search = dialog(page).getByPlaceholder("Type to filter...");
  await expect(search).toBeFocused();
  await expect(dialog(page).getByRole("tab", { name: "Printer", exact: true })).toBeVisible();
  await expect(dialog(page).getByRole("tab", { name: "Filament", exact: true })).toBeVisible();
  await expect(dialog(page).getByRole("tab", { name: "Process", exact: true })).toBeVisible();
  await expect(dialog(page).getByRole("tab", { name: "Extruder", exact: true })).toBeVisible();
  await expect(dialog(page).locator('[data-option="retraction_length#0"]')).toBeVisible();
  await dialog(page).getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog(page)).toHaveCount(0);

  await page.keyboard.press("Control+Shift+E");
  await expect(dialog(page)).toBeVisible();
  await dialog(page).getByRole("tab", { name: "Process", exact: true }).click();
  await dialog(page).getByRole("tab", { name: "Quality", exact: true }).click();
  const layerRow = dialog(page).locator('[data-option="layer_height"]');
  await expect(layerRow.locator('input[type="checkbox"]')).toBeChecked();
  await search.fill("layer height");
  await expect(layerRow).toBeVisible();
  await expect(dialog(page).locator('[data-option="wall_loops"]')).toHaveCount(0);
  await search.fill("");

  await dialog(page).getByRole("tab", { name: "Filament", exact: true }).click();
  await expect(dialog(page).getByRole("tab", { name: "Bambu PLA Basic", exact: true })).toBeVisible();
  await dialog(page).getByRole("checkbox", { name: "Enable", exact: true }).check();
  const full = dialog(page).getByRole("checkbox", { name: "Full Publish", exact: true });
  await expect(full).toBeVisible();
  const longRow = dialog(page).locator('[data-option="filament_long_retractions_when_cut"]');
  await full.check();
  await expect(longRow.locator('input[type="checkbox"]')).toBeDisabled();
  await full.uncheck();
  await expect(longRow.locator('input[type="checkbox"]')).toBeEnabled();
  await dialog(page).getByRole("checkbox", { name: "Color", exact: true }).check();
  await dialog(page).getByRole("checkbox", { name: "Type", exact: true }).check();
  await longRow.locator('input[type="checkbox"]').check();

  const [download] = await Promise.all([
    page.waitForEvent("download"),
    dialog(page).getByRole("button", { name: "OK", exact: true }).click(),
  ]);
  expect(download.suggestedFilename()).toBe("brim-off.published.3mf");
  const downloaded = new Uint8Array(readFileSync((await download.path())!));
  const original = new Uint8Array(readFileSync(ORIGINAL));
  const actualMetadata = publishedMetadata(downloaded);
  const expectedMetadata = publishedMetadata(original);
  for (const key of KEYS) expect(actualMetadata[key], key).toBe(expectedMetadata[key]);
  expect(Object.keys(unzipSync(downloaded)).sort()).toEqual(Object.keys(unzipSync(original)).sort());
});

test("dual-extruder inner tabs use the caller's Left and Right Extruder titles", async ({ page }, info) => {
  test.setTimeout(120_000);
  await installPrinters(page, "Bambu Lab H2D");
  const source = `${repositoryRoot}tests/parity/master-extruder-id/stock-right-only.3mf`;
  const entries = unzipSync(readFileSync(source));
  const settings = "Metadata/project_settings.config";
  entries[settings] = strToU8(JSON.stringify({ ...JSON.parse(strFromU8(entries[settings])), master_extruder_id: "2" }));
  const project = info.outputPath("h2d-publish.3mf");
  writeFileSync(project, zipSync(entries));
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("button", { name: "File", exact: true }).click();
  await fileMenu(page).getByRole("menuitem", { name: "Publish 3MF…", exact: true }).click();
  await expect(dialog(page)).toBeVisible();
  await expect(dialog(page).getByRole("tab", { name: "Left Extruder", exact: true })).toBeVisible();
  await expect(dialog(page).getByRole("tab", { name: "Right Extruder", exact: true })).toBeVisible();
});

test("filament tab titles use the preset alias or bare name, not the text after the last slash", async ({ page }) => {
  test.setTimeout(120_000);
  await installPrinters(page, "Bambu Lab X1 Carbon");
  await page.getByTestId("import-input").setInputFiles(TWO_CATEGORIES);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("button", { name: "File", exact: true }).click();
  await fileMenu(page).getByRole("menuitem", { name: "Publish 3MF…", exact: true }).click();
  await expect(dialog(page)).toBeVisible();
  await dialog(page).getByRole("tab", { name: "Filament", exact: true }).click();
  await expect(dialog(page).getByRole("tab", { name: "Bambu Support For PLA/PETG", exact: true })).toBeVisible();
});

test("guide buttons are filled 24px accent circles with 16px icons", async ({ page }) => {
  test.setTimeout(120_000);
  await installPrinters(page, "Bambu Lab X1 Carbon");
  await page.getByTestId("import-input").setInputFiles(PROJECT);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("button", { name: "File", exact: true }).click();
  await fileMenu(page).getByRole("menuitem", { name: "Publish 3MF…", exact: true }).click();
  await expect(dialog(page)).toBeVisible();
  const guide = dialog(page).getByRole("link", { name: "Wiki Guide", exact: true });
  const style = await guide.evaluate((element) => {
    const css = getComputedStyle(element);
    const box = element.getBoundingClientRect();
    const icon = element.querySelector("img")!.getBoundingClientRect();
    return {
      background: css.backgroundColor,
      width: box.width,
      height: box.height,
      iconWidth: icon.width,
      iconHeight: icon.height,
    };
  });
  expect(style.background).not.toBe("rgba(0, 0, 0, 0)");
  expect(style.width).toBe(24);
  expect(style.height).toBe(24);
  expect(style.iconWidth).toBe(16);
  expect(style.iconHeight).toBe(16);
});

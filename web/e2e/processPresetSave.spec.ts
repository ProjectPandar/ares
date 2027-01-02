import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { choose, PRESETS } from "./lhPresets";

const cube = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
const PROFILE = "Stinger 0.30 mm process";
const ORIGINAL = "0.2";
const EDIT = "0.3";
const processCombo = (page: Page) => page.getByRole("button", { name: "Process preset", exact: true });
const layerHeight = (page: Page) => page.getByRole("textbox", { name: "layer_height", exact: true });
const dirty = (page: Page) => page.getByText("1 modified option", { exact: true });

test.use({ firstRunConfig: false });

async function setUpStinger(page: Page) {
  await page.goto("/");
  const printers = page.getByRole("dialog", { name: "Printer Selection" });
  await printers.getByRole("button", { name: PRESETS.vendor, exact: true }).click();
  await printers.getByRole("checkbox", { name: PRESETS.printer, exact: true }).check();
  await printers.getByRole("button", { name: "Next", exact: true }).click();
  const filaments = page.getByRole("dialog", { name: "Filament Selection" });
  await filaments.getByRole("button", { name: "Finish", exact: true }).click({ timeout: 60_000 });
  await expect(filaments).toHaveCount(0, { timeout: 60_000 });
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toHaveText(PRESETS.printer);
  await choose(page, "mouse", "Process preset", "System presets", PRESETS.process);
  await choose(page, "mouse", "Filament 1 preset", "System presets", PRESETS.filament);
  await expect(page.getByTestId("object-count")).toHaveText("0");
}

async function editLayerHeight(page: Page) {
  await layerHeight(page).fill(EDIT);
  await layerHeight(page).press("Enter");
  await expect(layerHeight(page)).toHaveValue(EDIT);
  await expect(dirty(page)).toBeVisible();
}

async function downloadConfig(page: Page, info: TestInfo, filename: string) {
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  const path = info.outputPath(filename);
  await download.saveAs(path);
  await info.attach(filename, { path, contentType: "text/plain" });
  const lines = readFileSync(path, "utf8").split("\n");
  const start = lines.indexOf("; CONFIG_BLOCK_START");
  const end = lines.indexOf("; CONFIG_BLOCK_END");
  expect(start, "the download contains a config block").toBeGreaterThanOrEqual(0);
  expect(end, "the config block is not empty").toBeGreaterThan(start + 1);
  return lines.slice(start + 1, end);
}

function configValue(lines: string[], key: string) {
  const prefix = `; ${key} = `;
  return lines.find((line) => line.startsWith(prefix))?.slice(prefix.length);
}

test("selected process settings can be edited and reset without a model", async ({ page }) => {
  await setUpStinger(page);
  await expect(layerHeight(page), "the Daily preset inherits a 0.2 mm layer height").toHaveValue(ORIGINAL);
  await choose(page, "mouse", "Process preset", "System presets", "0.14mm Detail @LH Stinger");
  await expect(layerHeight(page)).toHaveValue("0.14");
  await choose(page, "mouse", "Process preset", "System presets", PRESETS.process);
  await expect(layerHeight(page)).toHaveValue(ORIGINAL);
  await expect(layerHeight(page)).toBeEditable();

  await editLayerHeight(page);
  await page.getByRole("button", { name: "Reset all", exact: true }).click();
  await expect(layerHeight(page)).toHaveValue(ORIGINAL);
  await expect(dirty(page)).toHaveCount(0);
  await editLayerHeight(page);

  await page.reload();
  await expect(processCombo(page)).toHaveText(PRESETS.process);
  await expect(layerHeight(page)).toHaveValue(ORIGINAL);
  await expect(dirty(page)).toHaveCount(0);
  await expect(page.getByTestId("object-count")).toHaveText("0");
});

test("a process saved without a model is restored and slices with its parent settings plus the edit", async ({
  page,
}, info) => {
  await setUpStinger(page);
  await expect(layerHeight(page)).toHaveValue(ORIGINAL);
  await editLayerHeight(page);

  const saveAs = page.getByRole("button", { name: "Save As", exact: true });
  const dialog = page.getByRole("dialog", { name: "Save preset", exact: true });
  const name = dialog.getByRole("textbox", { name: "Preset name", exact: true });
  const ok = dialog.getByRole("button", { name: "OK", exact: true });
  await saveAs.click();
  await name.fill(PRESETS.process);
  await expect(ok, "a system preset cannot be overwritten").toBeDisabled();
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(processCombo(page)).toHaveText(PRESETS.process);
  await expect(layerHeight(page)).toHaveValue(EDIT);
  await expect(dirty(page)).toBeVisible();

  await saveAs.click();
  await name.fill(PROFILE);
  await ok.click();
  await expect(dialog).toHaveCount(0);
  await expect(processCombo(page)).toHaveText(PROFILE);
  await expect(layerHeight(page)).toHaveValue(EDIT);
  await choose(page, "mouse", "Process preset", "User presets", PROFILE);

  await page.reload();
  await expect(processCombo(page)).toHaveText(PROFILE);
  await expect(page.getByTestId("object-count")).toHaveText("0");
  await expect(layerHeight(page)).toHaveValue(EDIT);
  await expect(dirty(page)).toHaveCount(0);
  await choose(page, "mouse", "Process preset", "User presets", PROFILE);

  await page.getByTestId("import-input").setInputFiles(cube);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(processCombo(page)).toHaveText(PROFILE);
  await expect(page.getByRole("button", { name: "Filament 1 preset", exact: true })).toHaveText(PRESETS.filament);
  const saved = await downloadConfig(page, info, "saved-process.gcode");

  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await choose(page, "mouse", "Process preset", "System presets", PRESETS.process);
  await expect(layerHeight(page)).toHaveValue(ORIGINAL);
  const parent = await downloadConfig(page, info, "parent-process.gcode");
  expect(configValue(parent, "print_settings_id")).toBe(PRESETS.process);
  expect(configValue(parent, "layer_height")).toBe(ORIGINAL);
  expect(configValue(saved, "print_settings_id")).toBe(PROFILE);
  expect(configValue(saved, "layer_height")).toBe(EDIT);
  expect(configValue(saved, "inherits_group")?.split(";")[0].replace(/^"|"$/g, "")).toBe(PRESETS.process);
  expect(configValue(saved, "different_settings_to_system")?.split(";")[0]).toBe("layer_height");

  // Preset.cpp:3509-3586, 805-847: the name and parent change with the save. The parent
  // diff contains layer_height and the process extruder identity/variant keys, whose values
  // do not change. PresetBundle.cpp:5789-5836 exports inheritance and diff as group lines.
  const changed = ["layer_height", "print_settings_id", "inherits_group", "different_settings_to_system"];
  const unchanged = (lines: string[]) => lines.filter((line) => !changed.some((key) => line.startsWith(`; ${key} = `)));
  expect(unchanged(saved), "all other exported config values equal the parent preset's").toEqual(unchanged(parent));
});

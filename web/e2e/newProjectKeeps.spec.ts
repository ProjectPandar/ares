// New Project keeps the project's palette, flush data and mixed slots: the original's new_project only resets the
// model and reloads presets (Plater.cpp:16112-16200, :10858-10943); see docs/architecture/2026-12-31-new-project-state.md.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { addMixed, panel, saveProject } from "./mixedFilamentProject";
import { choosePrinterOption } from "./printerOptions";

const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));
const MODEL_FILE = "Metadata/model_settings.config";
const PRINTER = "Bambu Lab H2C 0.4 nozzle";
const PLA = "Bambu PLA Basic @BBL H2C";

async function rememberH2C(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await page.evaluate(
    ({ printer, pla }) => {
      const config = JSON.parse(localStorage.getItem("ares.config")!);
      config.printer = printer;
      config.printers = {
        ...config.printers,
        [printer]: {
          process: "0.20mm Standard @BBL H2C",
          filaments: [pla],
          filamentColours: ["#F2754E"],
          filamentMultiColours: ["#F2754E"],
          filamentColourTypes: ["1"],
          flushVolumesMatrix: [0, 0],
          flushVolumesVector: [140, 140, 140, 140],
          flushMultiplier: [0.3, 1],
        },
      };
      localStorage.setItem("ares.config", JSON.stringify(config));
    },
    { printer: PRINTER, pla: PLA },
  );
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  const printerPreset = page.getByRole("button", { name: "Printer preset", exact: true });
  await expect(printerPreset).toHaveAttribute("title", PRINTER, { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
}

async function recolour(page: Page, slot: number, hex: string) {
  await page.getByTestId(`filament-swatch-${slot}`).click();
  const picker = page.getByRole("dialog", { name: "Color Picker", exact: true });
  await expect(picker).toBeVisible();
  const field = picker.getByRole("textbox", { name: "Hex color", exact: true });
  await field.fill(hex);
  await field.press("Enter");
  await picker.getByRole("button", { name: "OK", exact: true }).click();
  await expect(picker).toHaveCount(0);
}

test("New Project keeps the palette, flush data, map and mixed slot of the project", async ({ page }, info) => {
  test.setTimeout(300_000);
  await rememberH2C(page);
  await page.getByTestId("import-input").setInputFiles(fixture("cube10.stl"));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("button", { name: "Add one filament", exact: true }).click();
  await expect(page.getByTestId("filament-swatch-2")).toBeVisible();
  await recolour(page, 1, "00C1AE");
  await recolour(page, 2, "ABFECD");
  await addMixed(page);
  await expect(panel(page)).toContainText("1 50% + 2 50%");

  await page.getByRole("button", { name: "Flushing volumes", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Flushing volumes for filament change", exact: true });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("combobox", { name: "Extruder", exact: true }).selectOption({ index: 0 });
  const cell = dialog.getByRole("spinbutton", {
    name: "Flushing volume from filament 1 to filament 2",
    exact: true,
  });
  await cell.fill("222");
  await dialog.getByRole("spinbutton", { name: "Multiplier", exact: true }).fill("0.7");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);

  const grouping = page.getByRole("radiogroup", { name: "Filament grouping" });
  await grouping.getByRole("radio", { name: /Custom Mode/ }).check();
  const move = page.getByRole("button", { name: "Move filament 1 to the right nozzle", exact: true });
  if (await move.count()) await move.click();
  else await page.getByRole("button", { name: "Move filament 2 to the left nozzle", exact: true }).click();
  await choosePrinterOption(page.getByRole("button", { name: "Plate type", exact: true }), "Textured PEI Plate");

  const aPath = info.outputPath("file-a.3mf");
  const a = await saveProject(page, aPath);
  expect(a.filament_is_mixed).toEqual(["0", "0", "1"]);
  expect(a.filament_mixed_components).toEqual(["", "", "1,2"]);
  expect(a.filament_mixed_sublayer_ratios).toEqual(["", "", "0.5000,0.5000"]);
  expect(a.filament_colour?.[0]).toBe("#00C1AE");
  expect(a.filament_colour?.[1]).toBe("#ABFECD");
  expect((a.flush_multiplier as string[]).map(Number)).toContain(0.7);
  expect(a.filament_map_mode).toBe("Manual");
  expect(a.curr_bed_type).toBe("Textured PEI Plate");

  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "New Project", exact: true }).click();
  const question = page.getByRole("alertdialog", { name: "Ares - Save" });
  if (await question.isVisible()) await question.getByRole("button", { name: "No", exact: true }).click();
  const empty = page.getByTestId("status");
  await expect(empty).toHaveText("Import a 3MF project or STL model to begin");
  await page.keyboard.press("Control+z");
  await expect(empty).toHaveText("Import a 3MF project or STL model to begin");

  await page.getByTestId("import-input").setInputFiles(fixture("cube10.stl"));
  await expect(empty).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(panel(page)).toContainText("1 50% + 2 50%");
  const bPath = info.outputPath("file-b.3mf");
  const b = await saveProject(page, bPath);

  const fixed = [
    "filament_settings_id",
    "filament_colour",
    "filament_colour_type",
    "filament_multi_colour",
    "flush_volumes_matrix",
    "flush_multiplier",
    "flush_volumes_vector",
    "filament_is_mixed",
    "filament_map",
    "filament_map_mode",
    "curr_bed_type",
    "nozzle_volume_type",
  ];
  const mixed = [...new Set([...Object.keys(a), ...Object.keys(b)])].filter((key) => key.startsWith("filament_mixed_"));
  for (const key of [...fixed, ...mixed]) expect(b[key], key).toEqual(a[key]);

  const modelSettings = strFromU8(unzipSync(readFileSync(bPath))[MODEL_FILE]!);
  const platerNames = [...modelSettings.matchAll(/<metadata key="plater_name" value="([^"]*)"\/>/g)].map(
    (match) => match[1],
  );
  expect(platerNames.every((name) => name === "")).toBe(true);
});

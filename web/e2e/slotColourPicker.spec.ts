import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { normalize } from "./orcaGcode";
import { platerExport, withoutCliGroups } from "./platerExport";
import { orcaPlate, withGuiConfig } from "./platerOracle";
import { nativeSelection, presetSelectProbe, PROJECT_CONFIG } from "./presetSelectOracle";
import { withSelectedPresets } from "./selectedPresetLines";

const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));

type Settings = Record<string, string | string[]>;

/** A copy of a fixture with its project settings edited, written next to the test's outputs. */
function editedProject(source: string, out: string, edit: (settings: Settings) => void) {
  const entries = unzipSync(readFileSync(fixture(source)));
  const settings = JSON.parse(strFromU8(entries[PROJECT_CONFIG]));
  edit(settings);
  entries[PROJECT_CONFIG] = strToU8(JSON.stringify(settings));
  writeFileSync(out, zipSync(entries));
  return out;
}

async function installBambuPrinters(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({
    timeout: 30_000,
  });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
}

async function openProject(page: Page, path: string) {
  await installBambuPrinters(page);
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 60_000,
  });
}

/** The project settings of a Save Project download. */
async function savedSettings(page: Page, path: string) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  const save = page.getByRole("menuitem", {
    name: "Save Project",
    exact: true,
  });
  await expect(save).toBeEnabled({ timeout: 5_000 });
  const [download] = await Promise.all([page.waitForEvent("download"), save.click()]);
  await download.saveAs(path);
  return strFromU8(unzipSync(readFileSync(path))[PROJECT_CONFIG]);
}

async function sliceDownload(page: Page, path: string) {
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", {
    timeout: 120_000,
  });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  await download.saveAs(path);
  return readFileSync(path, "utf8");
}

const configLine = (gcode: string, key: string) =>
  gcode
    .split("\n")
    .find((line) => line.startsWith(`; ${key} = `))
    ?.slice(key.length + 5);

async function openPicker(page: Page, slot: number) {
  const swatch = page.getByTestId(`filament-swatch-${slot}`);
  await expect(swatch).toHaveAccessibleName("Click to select filament color");
  await swatch.click();
  const picker = page.getByRole("dialog", {
    name: "Color Picker",
    exact: true,
  });
  await expect(picker).toBeVisible();
  return picker;
}

test("the slot colour picker sets a gradient that Save Project and the G-code follow and undo leaves", async ({
  page,
}, info) => {
  test.setTimeout(240_000);
  const project = editedProject("type1-compacted-exit/x1c-two-slots.3mf", info.outputPath("two-slots.3mf"), (s) => {
    s.enable_prime_tower = "0";
    (s.different_settings_to_system as string[])[0] = "enable_prime_tower";
  });
  await openProject(page, project);
  const swatch = page.getByTestId("filament-swatch-2");
  await expect(swatch).toHaveCSS("background-color", "rgb(48, 124, 192)");
  const original = await savedSettings(page, info.outputPath("original.3mf"));

  let picker = await openPicker(page, 2);
  const hex = picker.getByRole("textbox", { name: "Hex color", exact: true });
  await expect(hex).toHaveValue("307CC0FF");
  await hex.fill("123456");
  await picker.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(picker).toHaveCount(0);
  expect(await savedSettings(page, info.outputPath("cancelled.3mf"))).toBe(original);

  picker = await openPicker(page, 2);
  await picker.getByRole("button", { name: "OK", exact: true }).click();
  await expect(picker).toHaveCount(0);
  expect(await savedSettings(page, info.outputPath("unchanged.3mf"))).toBe(original);

  picker = await openPicker(page, 2);
  await hex.fill("00c1ae");
  await hex.press("Enter");
  await picker.getByRole("checkbox", { name: "Gradient", exact: true }).check();
  const stops = picker.getByRole("group", { name: "Gradient", exact: true });
  await expect(stops.getByRole("radio")).toHaveCount(2);
  await expect(stops.getByRole("radio", { name: "Gradient color 1", exact: true })).toBeChecked();
  await expect(hex).toHaveValue("00C1AEFF");
  await stops.getByRole("radio", { name: "Gradient color 2", exact: true }).click();
  await hex.fill("0055FF");
  await hex.press("Enter");
  await picker.getByRole("button", { name: "OK", exact: true }).click();
  await expect(picker).toHaveCount(0);
  await expect(swatch).toHaveCSS("background-image", "linear-gradient(to right, rgb(0, 193, 174), rgb(0, 85, 255))");

  const saved = JSON.parse(await savedSettings(page, info.outputPath("gradient.3mf")));
  expect(saved.filament_colour).toEqual(["#CF3020", "#00C1AE"]);
  expect(saved.filament_multi_colour).toEqual(["#CF3020", "#00C1AE #0055FF"]);
  expect(saved.filament_colour_type).toEqual(["1", "0"]);
  expect(saved.flush_volumes_matrix).not.toEqual(JSON.parse(original).flush_volumes_matrix);

  const gcode = await sliceDownload(page, info.outputPath("gradient.gcode"));
  expect(configLine(gcode, "filament_colour")).toBe("#CF3020;#00C1AE");
  // escape_strings_cstyle (Config.cpp:113-121) quotes a value holding a space.
  expect(configLine(gcode, "filament_multi_colour")).toBe('#CF3020;"#00C1AE #0055FF"');
  expect(configLine(gcode, "extruder_colour")).toBe("#CF3020;#00C1AE");
  expect(configLine(gcode, "filament_colour_type")).toBeUndefined();

  // A colour edit takes no undo snapshot (sync_colour_config, PresetComboBoxes.cpp:1629-1663), and undo restores no
  // project config (Plater.cpp:15415-15554). Undo is a Prepare action: Preview binds no undo key (Plater.cpp:8125,
  // 8228) and can_undo needs the 3D view (Plater.cpp:24049).
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await page.keyboard.press("Control+z");
  await expect(swatch).toHaveCSS("background-image", "linear-gradient(to right, rgb(0, 193, 174), rgb(0, 85, 255))");
  expect(JSON.parse(await savedSettings(page, info.outputPath("undone.3mf")))).toEqual(saved);
});

test("a colour edit remembers only its own slot's colour keys", async ({ page }) => {
  test.setTimeout(180_000);
  // The X1 Carbon's remembered selection: slot 1 has an empty multi-colour entry and a one-colour type "0".
  // export_selections (PresetBundle.cpp:4264-4273) stores the three keys verbatim, so they stay as they are.
  const printer = "Bambu Lab X1 Carbon 0.4 nozzle";
  await installBambuPrinters(page);
  await page.evaluate((name) => {
    const config = JSON.parse(localStorage.getItem("ares.config")!);
    config.printers = {
      ...config.printers,
      [name]: {
        process: "0.20mm Standard @BBL X1C",
        filaments: ["Bambu PLA Basic @BBL X1C", "Bambu PLA Basic @BBL X1C"],
        filamentColours: ["#CF3020", "#307CC0"],
        filamentMultiColours: ["", "#307CC0"],
        filamentColourTypes: ["0", "1"],
        flushVolumesMatrix: [0, 205, 229, 0],
        flushVolumesVector: [140, 140, 140, 140],
        flushMultiplier: [0.3],
      },
    };
    localStorage.setItem("ares.config", JSON.stringify(config));
  }, printer);
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(fixture("cube10.stl"));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  // Choosing the printer restores its remembered selection (PresetBundle::update_selections).
  const printerPreset = page.getByRole("button", { name: "Printer preset", exact: true });
  await printerPreset.click();
  await page.getByRole("option", { name: "Bambu Lab X1 Carbon", exact: true }).click();
  await expect(printerPreset).toHaveAttribute("title", printer, { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect(page.getByTestId("filament-swatch-1")).toHaveCSS("background-color", "rgb(207, 48, 32)");
  const picker = await openPicker(page, 2);
  const hex = picker.getByRole("textbox", { name: "Hex color", exact: true });
  await hex.fill("00c1ae");
  await hex.press("Enter");
  await picker.getByRole("button", { name: "OK", exact: true }).click();
  await expect(picker).toHaveCount(0);
  await expect(page.getByTestId("filament-swatch-2")).toHaveCSS("background-color", "rgb(0, 193, 174)");

  const remembered = await page.evaluate(
    (name) => JSON.parse(localStorage.getItem("ares.config")!).printers[name] as Record<string, unknown>,
    printer,
  );
  expect(remembered).toMatchObject({
    filamentColours: ["#CF3020", "#00C1AE"],
    filamentMultiColours: ["", "#00C1AE"],
    filamentColourTypes: ["0", "1"],
  });
});

test("a colour picked for a single filament slices like OrcaSlicer opening that colour", async ({ page }, info) => {
  test.setTimeout(300_000);
  const source = "auto-brim-rotated-instance/unrotated-auto.3mf";
  // A single requested size avoids the CLI-only preset refresh's multi-size formatting.
  const thumbnailSize = "48x48/PNG";
  const withThumbnails = (settings: Settings) => {
    settings.thumbnails = thumbnailSize;
    const differences = settings.different_settings_to_system as string[];
    differences[differences.length - 1] = "thumbnails";
  };
  await openProject(page, editedProject(source, info.outputPath("original.3mf"), withThumbnails));
  const picker = await openPicker(page, 1);
  const hex = picker.getByRole("textbox", { name: "Hex color", exact: true });
  await hex.fill("2E8B57");
  await hex.press("Enter");
  await picker.getByRole("spinbutton", { name: "Opacity percent", exact: true }).fill("50");
  await picker.getByRole("button", { name: "OK", exact: true }).click();
  await expect(picker).toHaveCount(0);
  const browser = await sliceDownload(page, info.outputPath("browser.gcode"));
  expect(configLine(browser, "filament_colour")).toBe("#2E8B5780");

  // The independent route never sees an Ares export: it opens the fixture holding the picked colour.
  const expected = editedProject(source, info.outputPath("picked.3mf"), (settings) => {
    withThumbnails(settings);
    settings.filament_colour = ["#2E8B5780"];
    settings.filament_multi_colour = ["#2E8B5780"];
    settings.filament_colour_type = ["1"];
  });
  const probe = presetSelectProbe();
  test.skip(probe === null, "OrcaSlicer preset selection probe unavailable");
  const selection = nativeSelection(probe!, `${info.outputPath("preset-selection")}/`, expected, ["BBL"]);
  const reference = platerExport(selection, expected, info.outputPath("reference.3mf"));
  const leg = process.env.ARES_PARITY_SEEDED_REFERENCE === "1" ? "seeded" : "official";
  const native = orcaPlate(reference, 1, leg);
  test.skip(native === null, `${leg} OrcaSlicer unavailable`);
  const composed = withGuiConfig(
    withoutCliGroups(withSelectedPresets(native!, selection), selection),
    selection,
    reference,
    leg,
  );
  const actual = normalize(browser, "Ares");
  writeFileSync(info.outputPath("native.normalized.gcode"), composed);
  writeFileSync(info.outputPath("browser.normalized.gcode"), actual);
  expect(composed.split("\n")).toContain("; filament_colour = #2E8B5780");
  expect(actual === composed, `download equals ${leg} OrcaSlicer`).toBe(true);
});

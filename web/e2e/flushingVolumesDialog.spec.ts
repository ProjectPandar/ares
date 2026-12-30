import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { expect, type Locator, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { normalize } from "./orcaGcode";
import { platerExport, withoutCliGroups } from "./platerExport";
import { orcaPlate, withGuiConfig } from "./platerOracle";
import { nativeSelection, presetSelectProbe, PROJECT_CONFIG } from "./presetSelectOracle";
import { withSelectedPresets } from "./selectedPresetLines";

const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));

type Settings = Record<string, string | string[]>;

// WipingDialog.html's cell colours and set_flushing_volume_warning's border (Plater.cpp:6702-6709).
const RED = "rgb(255, 0, 0)";
const ORANGE = "rgb(255, 165, 0)";
const WARNING = "rgb(255, 111, 0)";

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
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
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
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

/** The project settings of a Save Project download. */
async function savedSettings(page: Page, path: string) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  const saveItem = page.getByRole("menuitem", { name: "Save Project", exact: true });
  const pending = page.waitForEvent("download");
  if ((await saveItem.getAttribute("aria-disabled")) === "true") {
    await page.getByRole("menuitem", { name: "Save Project as…", exact: true }).click();
    await page.getByRole("dialog", { name: "Save file as" }).getByRole("button", { name: "Save", exact: true }).click();
  } else await saveItem.click();
  const download = await pending;
  await download.saveAs(path);
  return strFromU8(unzipSync(readFileSync(path))[PROJECT_CONFIG]);
}

async function sliceDownload(page: Page, path: string) {
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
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

const flushingVolumes = (page: Page) => page.getByRole("button", { name: "Flushing volumes", exact: true });

async function openDialog(page: Page) {
  await flushingVolumes(page).click();
  const dialog = page.getByRole("dialog", { name: "Flushing volumes for filament change", exact: true });
  await expect(dialog).toBeVisible();
  return dialog;
}

const cell = (dialog: Locator, from: number, to: number) =>
  dialog.getByRole("spinbutton", { name: `Flushing volume from filament ${from} to filament ${to}`, exact: true });

const multiplier = (dialog: Locator) => dialog.getByRole("spinbutton", { name: "Multiplier", exact: true });

test("the flushing volumes dialog edits what Save Project and the G-code follow and undo leaves", async ({
  page,
}, info) => {
  test.setTimeout(300_000);
  const source = "type1-compacted-exit/x1c-two-slots.3mf";
  // Without the prime tower's unrelated arc quantization, and with one thumbnail size for the native route.
  const thumbnailSize = "48x48/PNG";
  const comparable = (settings: Settings) => {
    settings.enable_prime_tower = "0";
    settings.thumbnails = thumbnailSize;
    const differences = settings.different_settings_to_system as string[];
    differences[0] = "enable_prime_tower";
    differences[differences.length - 1] = "thumbnails";
  };
  await openProject(page, editedProject(source, info.outputPath("two-slots.3mf"), comparable));
  // The project's multiplier is 0.3, so the button warns (is_flush_config_modified).
  await expect(flushingVolumes(page)).toHaveCSS("border-color", WARNING);
  const original = await savedSettings(page, info.outputPath("original.3mf"));

  let dialog = await openDialog(page);
  await expect(dialog).toContainText("re-calculate your flushing volumes");
  await expect(dialog).toContainText("You could disable the auto-calculate in Orca Slicer > Preferences");
  await expect(dialog.getByText(/^Suggestion: Flushing Volume in range \[\d+, 900\]$/)).toBeVisible();
  await expect(dialog.getByRole("combobox", { name: "Extruder", exact: true })).toHaveCount(0);
  // The cells show the stored matrix [0, 205, 229, 0] times 0.3, rounded.
  await expect(multiplier(dialog)).toHaveValue("0.3");
  await expect(cell(dialog, 1, 2)).toHaveValue("62");
  await expect(cell(dialog, 2, 1)).toHaveValue("69");
  await expect(cell(dialog, 1, 1)).toHaveValue("0");
  await expect(cell(dialog, 1, 1)).not.toBeEditable();
  await cell(dialog, 1, 2).fill("100");
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(await savedSettings(page, info.outputPath("cancelled.3mf"))).toBe(original);

  dialog = await openDialog(page);
  await expect(cell(dialog, 1, 2)).toHaveValue("62");
  await cell(dialog, 1, 2).fill("0");
  // Below the minimum volume.
  await expect(cell(dialog, 1, 2)).toHaveCSS("color", RED);
  await cell(dialog, 2, 1).fill("777");
  await expect(cell(dialog, 2, 1)).toHaveCSS("color", ORANGE);
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  expect(await savedSettings(page, info.outputPath("escaped.3mf"))).toBe(original);

  // Re-calculate and multiplier 1 store the defaults, which clears the warning.
  dialog = await openDialog(page);
  await cell(dialog, 1, 2).fill("777");
  await dialog.getByRole("button", { name: "Re-calculate", exact: true }).click();
  await expect(cell(dialog, 1, 2)).not.toHaveValue("777");
  await multiplier(dialog).fill("1");
  for (const [from, to] of [
    [1, 2],
    [2, 1],
  ]) {
    await expect(cell(dialog, from, to)).not.toHaveCSS("color", ORANGE);
    await expect(cell(dialog, from, to)).not.toHaveCSS("color", RED);
  }
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(flushingVolumes(page)).not.toHaveCSS("border-color", WARNING);
  const recalculated = await savedSettings(page, info.outputPath("recalculated.3mf"));
  expect(JSON.parse(recalculated).flush_multiplier).toEqual(["1"]);
  expect(JSON.parse(recalculated).flush_volumes_matrix).not.toEqual(JSON.parse(original).flush_volumes_matrix);

  // An edit stores raw = round(display / multiplier).
  dialog = await openDialog(page);
  await multiplier(dialog).fill("0.5");
  await cell(dialog, 1, 2).fill("150");
  await cell(dialog, 2, 1).fill("90");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(flushingVolumes(page)).toHaveCSS("border-color", WARNING);
  const saved = JSON.parse(await savedSettings(page, info.outputPath("edited.3mf")));
  expect(saved.flush_volumes_matrix.map(Number)).toEqual([0, 300, 180, 0]);
  expect(saved.flush_multiplier.map(Number)).toEqual([0.5]);
  const browser = await sliceDownload(page, info.outputPath("browser.gcode"));
  // The G-code writes the matrix times the multiplier (GCode.cpp:8275-8293).
  expect(configLine(browser, "flush_volumes_matrix")).toBe("0,150,90,0");
  expect(configLine(browser, "flush_multiplier")).toBe("0.5");

  // The dialog takes no undo snapshot (open_flushing_dialog, WipeTowerDialog.cpp:273-290), and undo and redo restore
  // no project config (Plater.cpp:15415-15554). Undo is a Prepare action (Plater.cpp:8125, 8228, 24049).
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await page.keyboard.press("Control+z");
  await expect(flushingVolumes(page)).toHaveCSS("border-color", WARNING);
  expect(JSON.parse(await savedSettings(page, info.outputPath("undone.3mf")))).toEqual(saved);
  await page.keyboard.press("Control+y");
  await expect(flushingVolumes(page)).toHaveCSS("border-color", WARNING);
  expect(JSON.parse(await savedSettings(page, info.outputPath("redone.3mf")))).toEqual(saved);

  // The button shows with the Delete button: more than one physical slot (Plater.cpp:6583-6597).
  await page.getByRole("button", { name: "Remove last filament", exact: true }).click();
  await expect(page.getByTestId("filament-swatch-2")).toHaveCount(0);
  await expect(flushingVolumes(page)).toHaveCount(0);

  // The independent route never sees an Ares export: it opens the fixture holding the edited values.
  const expected = editedProject(source, info.outputPath("edited-reference.3mf"), (settings) => {
    comparable(settings);
    settings.flush_volumes_matrix = ["0", "300", "180", "0"];
    settings.flush_multiplier = ["0.5"];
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
  expect(composed.split("\n")).toContain("; flush_volumes_matrix = 0,150,90,0");
  expect(actual === composed, `download equals ${leg} OrcaSlicer`).toBe(true);
});

/**
 * Holds every Web Worker message event while `hold.on` is set, at the browser's `onmessage` seam, and delivers them
 * in order once released, so a page's work on worker replies waits for the test.
 */
function holdWorkerMessages() {
  const hold = { on: false, held: [] as (() => void)[] };
  Object.defineProperty(globalThis, "workerMessageHold", { value: hold });
  const original = Object.getOwnPropertyDescriptor(Worker.prototype, "onmessage")!;
  Object.defineProperty(Worker.prototype, "onmessage", {
    ...original,
    set(this: Worker, handler: ((event: MessageEvent) => void) | null) {
      const deliver =
        handler && ((event: MessageEvent) => (hold.on ? hold.held.push(() => handler(event)) : handler(event)));
      original.set!.call(this, deliver);
    },
  });
}

test("a press while the added slot's data loads opens the table of the current slots", async ({ page }, info) => {
  test.setTimeout(180_000);
  await page.addInitScript(holdWorkerMessages);
  await openProject(page, fixture("type1-compacted-exit/x1c-two-slots.3mf"));
  await expect(flushingVolumes(page)).toBeEnabled();
  // Sidebar::add_filament adds the slot at once (Plater.cpp:5826-5829), so a press after it builds the dialog over
  // three slots (WipeTowerDialog.cpp:273-278, 335-345). The worker's replies are held from the commit that draws the
  // new swatch, so the button's data for three slots cannot load before the press.
  const holding = await page.evaluateHandle(() => ({
    started: new Promise<void>((resolve) => {
      const observer = new MutationObserver(() => {
        if (!document.querySelector('[data-testid="filament-swatch-3"]')) return;
        observer.disconnect();
        (globalThis as unknown as { workerMessageHold: { on: boolean } }).workerMessageHold.on = true;
        resolve();
      });
      observer.observe(document.body, { childList: true, subtree: true });
    }),
  }));
  await page.getByRole("button", { name: "Add one filament", exact: true }).click();
  await holding.evaluate(({ started }) => started);
  await flushingVolumes(page).click();
  type Hold = { workerMessageHold: { on: boolean; held: (() => void)[] } };
  // The reload's reply arrives after the press; it is released only once held, so the press came before it.
  await expect
    .poll(() => page.evaluate(() => (globalThis as unknown as Hold).workerMessageHold.held.length), {
      message: "the reload's worker reply held after the press",
      timeout: 60_000,
    })
    .toBeGreaterThan(0);
  await page.evaluate(() => {
    const hold = (globalThis as unknown as Hold).workerMessageHold;
    hold.on = false;
    for (const deliver of hold.held.splice(0)) deliver();
  });
  const dialog = page.getByRole("dialog", { name: "Flushing volumes for filament change", exact: true });
  await expect(dialog).toBeVisible();
  await expect(cell(dialog, 3, 3)).toBeVisible();
  const shown: string[] = [];
  for (let from = 1; from <= 3; from++)
    for (let to = 1; to <= 3; to++) shown.push(await cell(dialog, from, to).inputValue());
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  // BuildTableObjStr shows the stored matrix times the multiplier (WipeTowerDialog.cpp:335-401).
  const saved = JSON.parse(await savedSettings(page, info.outputPath("added.3mf")));
  const [times] = saved.flush_multiplier.map(Number);
  expect(shown).toEqual(saved.flush_volumes_matrix.map((raw: string) => String(Math.round(Number(raw) * times))));
});

test("the selected printer remembers the flushing volumes of the dialog and of a recolour", async ({ page }) => {
  test.setTimeout(180_000);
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
        filamentMultiColours: ["#CF3020", "#307CC0"],
        filamentColourTypes: ["1", "1"],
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
  const printerPreset = page.getByRole("button", { name: "Printer preset", exact: true });
  await printerPreset.click();
  await page.getByRole("option", { name: "Bambu Lab X1 Carbon", exact: true }).click();
  await expect(printerPreset).toHaveAttribute("title", printer, { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  const remembered = () =>
    page.evaluate(
      (name) => JSON.parse(localStorage.getItem("ares.config")!).printers[name] as Record<string, number[]>,
      printer,
    );

  // Choosing the printer recalculates the flush data it remembers (Plater.cpp:13035-13036), which the dialog shows
  // (export_selections, PresetBundle.cpp:4279-4292).
  await expect.poll(async () => (await remembered()).flushVolumesMatrix).not.toEqual([0, 205, 229, 0]);
  const recalculated = (await remembered()).flushVolumesMatrix;
  let dialog = await openDialog(page);
  await expect(cell(dialog, 1, 2)).toHaveValue(String(Math.round(recalculated[1] * 0.3)));
  await cell(dialog, 1, 2).fill("100");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect.poll(async () => (await remembered()).flushVolumesMatrix).toEqual([0, 333, recalculated[2], 0]);
  expect((await remembered()).flushMultiplier).toEqual([0.3]);

  // A recolour stores its recomputed transitions too (Plater.cpp:7020).
  await page.getByTestId("filament-swatch-2").click();
  const picker = page.getByRole("dialog", { name: "Color Picker", exact: true });
  const hex = picker.getByRole("textbox", { name: "Hex color", exact: true });
  await hex.fill("00c1ae");
  await hex.press("Enter");
  await picker.getByRole("button", { name: "OK", exact: true }).click();
  await expect(picker).toHaveCount(0);
  await expect.poll(async () => (await remembered()).flushVolumesMatrix[1]).not.toBe(333);
  const matrix = (await remembered()).flushVolumesMatrix;
  dialog = await openDialog(page);
  await expect(cell(dialog, 1, 2)).toHaveValue(String(Math.round(matrix[1] * 0.3)));
  await expect(cell(dialog, 2, 1)).toHaveValue(String(Math.round(matrix[2] * 0.3)));
});

test("an H2D names its extruders Left and Right and keeps their tables apart", async ({ page }, info) => {
  test.setTimeout(180_000);
  // Both nozzles' matrices are [0, 140, 140, 0] with multiplier 1. Master extruder 2 is the legal variant for
  // the TPU slot (dualExtruder.spec.ts).
  const h2d = editedProject("master-extruder-id/stock-right-only.3mf", info.outputPath("h2d-legal.3mf"), (s) => {
    s.master_extruder_id = "2";
  });
  await openProject(page, h2d);
  const dialog = await openDialog(page);
  const extruder = dialog.getByRole("combobox", { name: "Extruder", exact: true });
  // No tool_head_display_names for the H2D: get_toolhead_display_name's Left/Right fallback
  // (DevConfigUtil.cpp:415-424), the first option named after extruder 1 (WipeTowerDialog.cpp:403-457).
  await expect(extruder.getByRole("option")).toHaveText(["Left extruder", "Right extruder"]);
  await expect(cell(dialog, 1, 2)).toHaveValue("140");
  await cell(dialog, 1, 2).fill("200");
  await extruder.selectOption({ label: "Right extruder" });
  await expect(cell(dialog, 1, 2)).toHaveValue("140");
  await extruder.selectOption({ label: "Left extruder" });
  await expect(cell(dialog, 1, 2)).toHaveValue("200");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  const saved = JSON.parse(await savedSettings(page, info.outputPath("h2d.3mf")));
  expect(saved.flush_volumes_matrix.map(Number)).toEqual([0, 200, 140, 0, 0, 140, 140, 0]);
});

test("an X2D names its extruders from its tool head display names", async ({ page }) => {
  test.setTimeout(120_000);
  // resources/printers/N6.json:99-110: extruder 1 is "Main", extruder 0 "Auxiliary".
  await openProject(page, fixture("generated-printer-ids/input.3mf"));
  const dialog = await openDialog(page);
  await expect(dialog.getByRole("combobox", { name: "Extruder", exact: true }).getByRole("option")).toHaveText([
    "Main extruder",
    "Auxiliary extruder",
  ]);
});

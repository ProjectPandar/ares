import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strFromU8, unzipSync } from "fflate";
import { expect, type Locator, type Page } from "@playwright/test";
import { downloadProjectFile } from "./projectDownload";
import { test } from "./failureDiagnostics";
import { PROJECT_CONFIG } from "./presetSelectOracle";
import {
  heldRecalculations,
  holdRecalculationReplies,
  holdRecalculations,
  outstandingRequests,
  releaseRecalculations,
} from "./recalculationHold";

// The recalculations OrcaSlicer runs with auto_calculate_flush = all (docs/architecture/web-flush-recalculation.md):
// a printer change rewrites every cell (Plater.cpp:13035-13036), a filament preset change its slot's row and
// column (13136-13137), and an added slot its own transitions (6029). The dialog's Re-calculate shows the same
// per-pair volumes (CalcFlushingVolumes), so a recalculated cell shows what Re-calculate shows.

const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));
const PRINTER = "Bambu Lab X1 Carbon 0.4 nozzle";
const PLA = "Bambu PLA Basic @BBL X1C";
const STORED = [0, 205, 229, 211, 0, 237, 241, 253, 0];

/** Installs every Bambu Lab model with the printer wizard, so the X1C joins the "System presets" group. */
async function installBambuLab(page: Page) {
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
}

/** Stores the X1C's selection with the `STORED` flush data, and also makes it the selected printer when `selected`. */
async function rememberPrinter(page: Page, selected = false) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await installBambuLab(page);
  await page.evaluate(
    ({ name, pla, matrix, select }) => {
      const config = JSON.parse(localStorage.getItem("ares.config")!);
      if (select) config.printer = name;
      config.printers = {
        ...config.printers,
        [name]: {
          process: "0.20mm Standard @BBL X1C",
          filaments: [pla, pla, pla],
          filamentColours: ["#CF3020", "#307CC0", "#00C1AE"],
          filamentMultiColours: ["#CF3020", "#307CC0", "#00C1AE"],
          filamentColourTypes: ["1", "1", "1"],
          flushVolumesMatrix: matrix,
          flushVolumesVector: [140, 140, 140, 140, 140, 140],
          flushMultiplier: [0.3],
        },
      };
      localStorage.setItem("ares.config", JSON.stringify(config));
    },
    { name: PRINTER, pla: PLA, matrix: STORED, select: selected },
  );
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
}

async function importCube(page: Page) {
  await page.getByTestId("import-input").setInputFiles(fixture("cube10.stl"));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function choosePrinter(page: Page) {
  const printerPreset = page.getByRole("button", { name: "Printer preset", exact: true });
  await printerPreset.click();
  await page.getByRole("option", { name: "Bambu Lab X1 Carbon", exact: true }).click();
  await expect(printerPreset).toHaveAttribute("title", PRINTER, { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
}

const remembered = (page: Page) =>
  page.evaluate(
    (name) => JSON.parse(localStorage.getItem("ares.config")!).printers[name] as Record<string, number[]>,
    PRINTER,
  );

async function openDialog(page: Page) {
  await page.getByRole("button", { name: "Flushing volumes", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Flushing volumes for filament change", exact: true });
  await expect(dialog).toBeVisible();
  return dialog;
}

const cell = (dialog: Locator, from: number, to: number) =>
  dialog.getByRole("spinbutton", { name: `Flushing volume from filament ${from} to filament ${to}`, exact: true });

/** The shown off-diagonal cells of a `count`-slot table, by "from-to". */
async function cells(dialog: Locator, count: number) {
  const shown: Record<string, string> = {};
  for (let from = 1; from <= count; from++)
    for (let to = 1; to <= count; to++)
      if (from !== to) shown[`${from}-${to}`] = await cell(dialog, from, to).inputValue();
  return shown;
}

/** The cells Re-calculate would show; the dialog is closed with Cancel, which stores nothing. */
async function recalculated(dialog: Locator, count: number) {
  await dialog.getByRole("button", { name: "Re-calculate", exact: true }).click();
  const shown = await cells(dialog, count);
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  return shown;
}

/** Save Project's project config. */
async function savedSettings(page: Page, path: string) {
  await downloadProjectFile(page, path);
  return JSON.parse(strFromU8(unzipSync(readFileSync(path))[PROJECT_CONFIG])) as Record<string, string[]>;
}

/** Save Project's flush keys. */
async function saved(page: Page, path: string) {
  const settings = await savedSettings(page, path);
  return { matrix: settings.flush_volumes_matrix.map(Number), multiplier: settings.flush_multiplier.map(Number) };
}

test("choosing a printer recalculates its remembered flushing volumes and keeps the multiplier", async ({
  page,
}, info) => {
  test.setTimeout(180_000);
  await rememberPrinter(page);
  await importCube(page);
  await choosePrinter(page);
  let dialog = await openDialog(page);
  const shown = await cells(dialog, 3);
  await expect(dialog.getByRole("spinbutton", { name: "Multiplier", exact: true })).toHaveValue("0.3");
  expect(await recalculated(dialog, 3)).toEqual(shown);
  const stored = await remembered(page);
  expect(stored.flushVolumesMatrix).not.toEqual(STORED);
  expect(stored.flushMultiplier).toEqual([0.3]);
  expect(await saved(page, info.outputPath("printer.3mf"))).toEqual({
    matrix: stored.flushVolumesMatrix,
    multiplier: [0.3],
  });
  dialog = await openDialog(page);
  expect(await cells(dialog, 3)).toEqual(shown);
});

test("choosing a filament recalculates its slot and keeps the dialog's other edits", async ({ page }, info) => {
  test.setTimeout(180_000);
  await rememberPrinter(page);
  await importCube(page);
  await choosePrinter(page);
  let dialog = await openDialog(page);
  for (const [from, to] of [
    [1, 2],
    [1, 3],
    [3, 1],
  ])
    await cell(dialog, from, to).fill("100");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect.poll(async () => (await remembered(page)).flushVolumesMatrix[2]).toBe(333);

  const combo = page.getByRole("button", { name: "Filament 2 preset", exact: true });
  await combo.click();
  const other = page.getByRole("option").filter({ hasNotText: PLA }).filter({ hasText: "@BBL X1C" }).first();
  const name = (await other.getAttribute("title"))!;
  await other.click();
  await expect(combo).toHaveAttribute("title", name, { timeout: 60_000 });

  dialog = await openDialog(page);
  const shown = await cells(dialog, 3);
  // Slot 1 <-> slot 3 keeps the edit; every transition of slot 2 is recalculated (Plater.cpp:7029-7128).
  expect([shown["1-3"], shown["3-1"]]).toEqual(["100", "100"]);
  const fresh = await recalculated(dialog, 3);
  for (const key of ["1-2", "2-1", "2-3", "3-2"]) expect(shown[key], key).toBe(fresh[key]);
  await expect.poll(async () => (await remembered(page)).flushVolumesMatrix[2]).toBe(333);
  const stored = await remembered(page);
  expect((await saved(page, info.outputPath("filament.3mf"))).matrix).toEqual(stored.flushVolumesMatrix);
});

test("choosing a printer with no model loaded recalculates what it remembers", async ({ page }) => {
  test.setTimeout(180_000);
  await rememberPrinter(page);
  await choosePrinter(page);
  await expect.poll(async () => (await remembered(page)).flushVolumesMatrix).not.toEqual(STORED);
  const stored = await remembered(page);
  expect(stored.flushMultiplier).toEqual([0.3]);
  // Loading a model changes no preset, so the dialog shows the recalculated matrix as stored.
  await importCube(page);
  const dialog = await openDialog(page);
  const shown = await cells(dialog, 3);
  expect(await recalculated(dialog, 3)).toEqual(shown);
  expect((await remembered(page)).flushVolumesMatrix).toEqual(stored.flushVolumesMatrix);
});

test("an added slot recalculates its own transitions and keeps the others", async ({ page }) => {
  test.setTimeout(180_000);
  await rememberPrinter(page);
  await importCube(page);
  await choosePrinter(page);
  let dialog = await openDialog(page);
  await cell(dialog, 1, 2).fill("100");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await page.getByRole("button", { name: "Add one filament", exact: true }).click();
  await expect(page.getByTestId("filament-swatch-4")).toBeVisible();
  dialog = await openDialog(page);
  const shown = await cells(dialog, 4);
  expect(shown["1-2"]).toBe("100");
  const fresh = await recalculated(dialog, 4);
  for (const key of ["1-4", "2-4", "3-4", "4-1", "4-2", "4-3"]) expect(shown[key], key).toBe(fresh[key]);
});

// Plater::load_files loads a file's project config only for a 3MF carrying one (Plater.cpp:9451, 9622); an STL adds
// its model only (Model::read_from_file, 9835), so project_config keeps the colours and flushing volumes that
// load_selections restored for the printer (PresetBundle.cpp:4082-4164).
test("loading an STL keeps the selected printer's remembered filament colours and flushing volumes", async ({
  page,
}) => {
  test.setTimeout(180_000);
  await rememberPrinter(page, true);
  const printerPreset = page.getByRole("button", { name: "Printer preset", exact: true });
  await expect(printerPreset).toHaveAttribute("title", PRINTER, { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await importCube(page);
  const swatches = page.getByTestId(/^filament-swatch-\d+$/);
  await expect(swatches).toHaveCount(3);
  for (const [index, colour] of ["rgb(207, 48, 32)", "rgb(48, 124, 192)", "rgb(0, 193, 174)"].entries())
    await expect(swatches.nth(index)).toHaveCSS("background-color", colour);
  const dialog = await openDialog(page);
  const expected: Record<string, string> = {};
  for (let from = 1; from <= 3; from++)
    for (let to = 1; to <= 3; to++)
      if (from !== to) expected[`${from}-${to}`] = String(Math.round(STORED[(from - 1) * 3 + to - 1] * 0.3));
  expect(await cells(dialog, 3)).toEqual(expected);
  expect((await remembered(page)).flushVolumesMatrix).toEqual(STORED);
});

// The palette and flush data a 3MF's project config gave the selection go with that project on New Project. The STL
// then slices with no project open: the default flush_volumes_vector (PrintConfig.cpp:8275) cut to a load/unload pair
// per filament (update_multi_material_filament_presets, PresetBundle.cpp:8633-8643), the value the preset slice's STL
// reference takes. As in the preset slice, a system printer with nothing remembered is picked after the 3MF opens,
// and the selection takes the open 3MF's flush data.
test("an STL in a new project after a 3MF with a longer purge vector saves one load/unload pair per filament", async ({
  page,
}, info) => {
  test.setTimeout(180_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(fixture("concentric-thick-polyline-rotation/x1c.3mf"));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await installBambuLab(page);
  await choosePrinter(page);
  const project = await savedSettings(page, info.outputPath("project.3mf"));
  expect(project.filament_settings_id, "the selection has one filament").toHaveLength(1);
  expect(project.flush_volumes_vector, "the selection keeps the 3MF's four load/unload pairs").toHaveLength(8);
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "New Project", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Import a 3MF project or STL model to begin");
  await importCube(page);
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  const settings = await savedSettings(page, info.outputPath("stl.3mf"));
  expect(settings.filament_settings_id, "the STL keeps the selected filament").toEqual(project.filament_settings_id);
  expect(settings.flush_volumes_vector, "one load/unload pair per filament, as with no project open").toEqual(
    settings.filament_settings_id.flatMap(() => ["140", "140"]),
  );
});

/** The X1C picked over a cube, after a dialog edit stores 100 for 1 -> 2, 1 -> 3 and 3 -> 1 (333 before the 0.3 multiplier). */
async function editedSelection(page: Page) {
  await page.addInitScript(holdRecalculationReplies);
  await rememberPrinter(page);
  await importCube(page);
  await choosePrinter(page);
  const dialog = await openDialog(page);
  for (const [from, to] of [
    [1, 2],
    [1, 3],
    [3, 1],
  ])
    await cell(dialog, from, to).fill("100");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect.poll(async () => (await remembered(page)).flushVolumesMatrix[2]).toBe(333);
}

/** Picks another X1C filament for slot 2, with the reply that carries its recalculation held. */
async function heldPick(page: Page) {
  const combo = page.getByRole("button", { name: "Filament 2 preset", exact: true });
  await expect(combo).toHaveAttribute("title", PLA);
  await combo.click();
  const other = page.getByRole("option").filter({ hasNotText: PLA }).filter({ hasText: "@BBL X1C" }).first();
  const name = (await other.getAttribute("title"))!;
  await holdRecalculations(page);
  await other.click();
  await expect
    .poll(() => heldRecalculations(page), { message: "the slot's recalculation reply held", timeout: 60_000 })
    .toBeGreaterThan(0);
  return { combo, name };
}

// on_select_preset recalculates the picked filament's slot in the combo's own selection event (Plater.cpp:13136-13138),
// so no state shows the new filament with the slot's previous cells. The reply that carries the recalculation is held:
// until it lands the dialog cannot open and the combo keeps the previous filament; once it lands, the filament and its
// recalculated cells appear together. A Save pressed meanwhile is a later event, so its file holds the pick.
test("a filament pick shows the new filament only with its slot's recalculated cells", async ({ page }, info) => {
  test.setTimeout(180_000);
  await editedSelection(page);
  const { combo, name } = await heldPick(page);

  // The recalculation has not landed: the pick is not shown yet.
  const flushingVolumes = page.getByRole("button", { name: "Flushing volumes", exact: true });
  await expect(flushingVolumes, "the dialog waits for the pick").toBeDisabled();
  await expect(combo, "the combo keeps the previous filament until the slot is recalculated").toHaveAttribute(
    "title",
    PLA,
  );
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "Save Project as…", exact: true }).click();
  const download = page.waitForEvent("download");
  await page.getByRole("dialog", { name: "Save file as" }).getByRole("button", { name: "Save", exact: true }).click();

  await releaseRecalculations(page);
  await (await download).saveAs(info.outputPath("held.3mf"));
  await expect(combo).toHaveAttribute("title", name, { timeout: 60_000 });
  await expect(flushingVolumes).toBeEnabled({ timeout: 60_000 });
  const dialog = await openDialog(page);
  const shown = await cells(dialog, 3);
  expect([shown["1-3"], shown["3-1"]], "the other slots keep the edit").toEqual(["100", "100"]);
  const fresh = await recalculated(dialog, 3);
  for (const key of ["1-2", "2-1", "2-3", "3-2"]) expect(shown[key], key).toBe(fresh[key]);
  await expect.poll(async () => (await remembered(page)).flushVolumesMatrix[2]).toBe(333);
  const stored = await remembered(page);
  const held = JSON.parse(strFromU8(unzipSync(readFileSync(info.outputPath("held.3mf")))[PROJECT_CONFIG]));
  expect(held.filament_settings_id[1], "the file saved meanwhile holds the pick").toBe(name);
  expect(held.flush_volumes_matrix.map(Number)).toEqual(stored.flushVolumesMatrix);
});

// Upstream's pick event finishes before the printer combo's event starts, so the pick and its recalculation are stored
// under the X1C (export_selections, Plater.cpp:7020) before the printer changes (13035-13036).
test("a printer chosen while a filament pick recalculates applies after the pick", async ({ page }) => {
  test.setTimeout(180_000);
  await editedSelection(page);
  const { name } = await heldPick(page);
  const printerPreset = page.getByRole("button", { name: "Printer preset", exact: true });
  await printerPreset.click();
  await page.getByRole("option", { name: "Bambu Lab P1S", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toBeVisible();
  // The printer change runs on until it needs a held reply: every step between its worker requests stays in one turn,
  // so a request of it is outstanding until then.
  await expect
    .poll(() => outstandingRequests(page), {
      message: "the printer change has gone as far as it can while the pick's reply is held",
      timeout: 60_000,
    })
    .toBe(0);

  await releaseRecalculations(page);
  await expect(printerPreset).toHaveAttribute("title", "Bambu Lab P1S 0.4 nozzle", { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  const x1c = await remembered(page);
  expect(x1c.filaments[1], "the pick is stored under the X1C").toBe(name);
  expect(x1c.flushVolumesMatrix[1], "slot 2 recalculated before the printer changed").not.toBe(333);
  expect([x1c.flushVolumesMatrix[2], x1c.flushVolumesMatrix[6]], "the other slots keep the edit").toEqual([333, 333]);
});

test("a colour change uses an edited printer nozzle volume", async ({ page }) => {
  test.setTimeout(180_000);
  await rememberPrinter(page);
  await importCube(page);
  await choosePrinter(page);
  const baseline = await (async () => {
    const dialog = await openDialog(page);
    const values = await recalculated(dialog, 3);
    return values;
  })();
  await page.keyboard.press("Control+f");
  const search = page.getByTestId("settings-search-dialog");
  await expect(search).toBeVisible();
  await page.getByTestId("settings-search-input").fill("Nozzle volume");
  await page.locator('[data-testid="settings-search-result"][data-key="nozzle_volume"]').first().click();
  await expect(search).toHaveCount(0);
  const printer = page.getByRole("dialog", { name: "Printer settings" });
  await expect(printer).toBeVisible();
  const volume = printer.getByRole("textbox", { name: "nozzle_volume", exact: true });
  await volume.fill("200");
  await volume.blur();
  await expect(volume).toHaveValue("200");
  await printer.getByRole("button", { name: "Close", exact: true }).click();
  await expect(printer).toHaveCount(0);
  for (const [slot, hex] of [
    [1, "00C1AE"],
    [2, "123456"],
    [3, "654321"],
  ] as const) {
    await page.getByTestId(`filament-swatch-${slot}`).click();
    const picker = page.getByRole("dialog", { name: "Color Picker", exact: true });
    await expect(picker).toBeVisible();
    const field = picker.getByRole("textbox", { name: "Hex color", exact: true });
    await field.fill(hex);
    await field.press("Enter");
    await picker.getByRole("button", { name: "OK", exact: true }).click();
    await expect(picker).toHaveCount(0);
  }
  let dialog = await openDialog(page);
  const shown = await cells(dialog, 3);
  const fresh = await recalculated(dialog, 3);
  expect(fresh).not.toEqual(baseline);
  expect(shown).toEqual(fresh);
  const combo = page.getByRole("button", { name: "Filament 2 preset", exact: true });
  await combo.click();
  const other = page.getByRole("option").filter({ hasNotText: PLA }).filter({ hasText: "@BBL X1C" }).first();
  const name = (await other.getAttribute("title"))!;
  await other.click();
  await expect(combo).toHaveAttribute("title", name, { timeout: 60_000 });
  dialog = await openDialog(page);
  const picked = await cells(dialog, 3);
  const pickedFresh = await recalculated(dialog, 3);
  for (const key of ["1-2", "2-1", "2-3", "3-2"]) expect(picked[key], key).toBe(pickedFresh[key]);
});

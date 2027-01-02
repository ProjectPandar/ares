import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

// Tab::on_value_change (Tab.cpp:2546-2557): long_retractions_when_cut recalculates every slot's
// flushing volumes when auto_calculate_flush == "all", for switching on and off, after the warning
// dialog. A field revert runs the same handler with the restored value. The recalculation writes
// the project's flush_volumes_matrix; it is not part of the preset, so undoing the preset edit
// does not bring a hand edit back. The Setting Overrides row filament_long_retractions_when_cut
// has the field id filament_long_retractions_when_cut#0, so the exact match in the original never
// runs: no warning and no recalculation.

const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));
const PRINTER = "Bambu Lab X1 Carbon 0.4 nozzle";
const PLA = "Bambu PLA Basic @BBL X1C";
const STORED = [0, 205, 229, 211, 0, 237, 241, 253, 0];

async function installBambuLab(page: Page) {
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
}

async function rememberPrinter(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await installBambuLab(page);
  await page.evaluate(
    ({ name, pla, matrix }) => {
      const config = JSON.parse(localStorage.getItem("ares.config")!);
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
    { name: PRINTER, pla: PLA, matrix: STORED },
  );
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  const mode = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await mode.boundingBox())!;
  await mode.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(mode).toHaveAttribute("aria-valuetext", "Expert settings");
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

async function openDialog(page: Page) {
  await page.getByRole("button", { name: "Flushing volumes", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Flushing volumes for filament change", exact: true });
  await expect(dialog).toBeVisible();
  return dialog;
}

const cell = (dialog: Locator, from: number, to: number) =>
  dialog.getByRole("spinbutton", { name: `Flushing volume from filament ${from} to filament ${to}`, exact: true });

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

async function openSetting(page: Page, key: string, title: string) {
  await page.getByTestId("settings-search-trigger").click();
  const search = page.getByTestId("settings-search-dialog");
  await expect(search).toBeVisible();
  await page.getByTestId("settings-search-input").fill("Long retraction when cut");
  await page.locator(`[data-testid="settings-search-result"][data-key="${key}"]`).first().click();
  await expect(search).toHaveCount(0);
  const dialog = page.getByRole("dialog", { name: title });
  await expect(dialog).toBeVisible();
  await expect(dialog.locator(`[data-option="${key}"]`)).toBeVisible();
  return dialog;
}

async function editMatrix(page: Page, values: [number, number][]) {
  const dialog = await openDialog(page);
  for (const [from, to] of values) await cell(dialog, from, to).fill("100");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
}

async function waitForRecalculation(page: Page) {
  const dialog = await openDialog(page);
  await expect(cell(dialog, 1, 2)).not.toHaveValue("100");
  return dialog;
}

test("printer long retractions recalculate every slot when toggled and reverted", async ({ page }) => {
  test.setTimeout(180_000);
  await rememberPrinter(page);
  await importCube(page);
  await choosePrinter(page);
  const edited: [number, number][] = [
    [1, 2],
    [1, 3],
    [3, 1],
  ];
  await editMatrix(page, edited);

  const openPrinter = () => openSetting(page, "long_retractions_when_cut", "Printer settings");
  const close = async (dialog: Locator) => {
    await dialog.getByRole("button", { name: "Close", exact: true }).click();
    await expect(dialog).toHaveCount(0);
  };

  let printer = await openPrinter();
  const option = printer.getByRole("checkbox", { name: "long_retractions_when_cut", exact: true });
  await expect(option).not.toBeChecked();
  await option.click();
  const warning = page.getByTestId("config-rules-dialog");
  await expect(warning).toBeVisible();
  await warning.getByRole("button", { name: "OK", exact: true }).click();
  await expect(warning).toHaveCount(0);
  await expect(option).toBeChecked();
  await close(printer);

  // On: every cell is recalculated, so the hand-edited cells are overwritten.
  let dialog = await waitForRecalculation(page);
  const on = await cells(dialog, 3);
  expect(on).toEqual(await recalculated(dialog, 3));

  // Off: the same recalculation overwrites a new hand edit.
  await editMatrix(page, edited);
  printer = await openPrinter();
  await option.click();
  await expect(option).not.toBeChecked();
  await close(printer);
  dialog = await waitForRecalculation(page);
  const off = await cells(dialog, 3);
  expect(off).toEqual(await recalculated(dialog, 3));
  expect(off).toEqual(on);

  // The field revert runs the handler with the restored value and recalcs every slot too.
  await editMatrix(page, edited);
  printer = await openPrinter();
  await printer.getByRole("checkbox", { name: "long_retractions_when_cut", exact: true }).click();
  await expect(warning).toBeVisible();
  await warning.getByRole("button", { name: "OK", exact: true }).click();
  await expect(warning).toHaveCount(0);
  await expect(printer.getByRole("checkbox", { name: "long_retractions_when_cut", exact: true })).toBeChecked();
  await printer.getByRole("button", { name: "Revert long_retractions_when_cut", exact: true }).click();
  await expect(printer.getByRole("checkbox", { name: "long_retractions_when_cut", exact: true })).not.toBeChecked();
  await close(printer);
  dialog = await waitForRecalculation(page);
  expect(await cells(dialog, 3)).toEqual(off);
});

test("filament long retractions do not warn or recalculate", async ({ page }) => {
  test.setTimeout(180_000);
  await rememberPrinter(page);
  await importCube(page);
  await choosePrinter(page);
  const edited: [number, number][] = [
    [1, 2],
    [1, 3],
    [3, 1],
  ];
  await editMatrix(page, edited);
  let dialog = await openDialog(page);
  const before = await cells(dialog, 3);
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);

  const openFilament = () => openSetting(page, "filament_long_retractions_when_cut", "Filament settings");
  const close = async (target: Locator) => {
    await target.getByRole("button", { name: "Close", exact: true }).click();
    await expect(target).toHaveCount(0);
  };
  const option = (target: Locator) =>
    target.getByRole("checkbox", { name: "filament_long_retractions_when_cut", exact: true });
  const unchanged = async () => {
    dialog = await openDialog(page);
    expect(await cells(dialog, 3)).toEqual(before);
    await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
    await expect(dialog).toHaveCount(0);
  };

  let filament = await openFilament();
  await expect(option(filament)).toBeChecked();
  await option(filament).click();
  await expect(option(filament)).not.toBeChecked();
  await expect(page.getByTestId("config-rules-dialog")).toHaveCount(0);
  await close(filament);
  await unchanged();

  filament = await openFilament();
  await option(filament).click();
  await expect(option(filament)).toBeChecked();
  await expect(page.getByTestId("config-rules-dialog")).toHaveCount(0);
  await close(filament);
  await unchanged();

  filament = await openFilament();
  await option(filament).click();
  await expect(option(filament)).not.toBeChecked();
  await filament.getByRole("button", { name: "Revert filament_long_retractions_when_cut", exact: true }).click();
  await expect(option(filament)).toBeChecked();
  await expect(page.getByTestId("config-rules-dialog")).toHaveCount(0);
  await close(filament);
  await unchanged();
});

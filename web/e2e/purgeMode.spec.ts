import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { PROJECT_CONFIG } from "./presetSelectOracle";

const a2l = "Bambu Lab A2L";
const h2c = "Bambu Lab H2C";
const p1s = "Bambu Lab P1S";
const a2lPreset = `${a2l} 0.4 nozzle`;
const h2cPreset = `${h2c} 0.4 nozzle`;
const p1sPreset = `${p1s} 0.4 nozzle`;
const a2lPla = "Bambu PLA Basic @BBL A2L 0.4 nozzle";
const h2cPla = "Bambu PLA Basic @BBL H2C 0.4 nozzle";
const p1sPla = "Bambu PLA Basic @BBL P1S 0.4 nozzle";
const cube = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
const printer = (page: Page) => page.getByRole("button", { name: "Printer preset", exact: true });
const purgeMode = (page: Page) => page.getByRole("button", { name: "Purge mode", exact: true });
const status = (page: Page) => page.getByTestId("status");

test.use({ firstRunConfig: false });

async function startProject(page: Page, preset = a2lPreset) {
  await page.addInitScript((config) => localStorage.setItem("ares.config", JSON.stringify(config)), {
    ...FIRST_RUN_CONFIG,
    installedPrinters: { BBL: { [a2l]: ["0.4"], [h2c]: ["0.4"], [p1s]: ["0.4"] } },
    installedFilaments: [a2lPla, h2cPla, p1sPla],
    printer: preset,
    printers: {
      [a2lPreset]: {
        filaments: [a2lPla],
        process: "0.20mm Standard @BBL A2L",
      },
      [h2cPreset]: {
        filaments: [h2cPla],
        process: "0.20mm Standard @BBL H2C",
      },
      [p1sPreset]: {
        filaments: [p1sPla],
        process: "0.20mm Standard @BBL X1C",
      },
    },
  });
  await page.goto("/#/prepare");
  await expect(printer(page)).toHaveAttribute("title", preset, {
    timeout: 60_000,
  });
  await openProject(page, cube);
}

async function openProject(page: Page, path: string) {
  await page.getByTestId("import-input").setInputFiles(path);
  if (path.endsWith(".3mf")) await page.getByRole("button", { name: "Open as project", exact: true }).click();
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function saveProject(page: Page, path: string) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  const item = page.getByRole("menuitem", {
    name: "Save Project",
    exact: true,
  });
  await expect(item).toBeEnabled();
  const [download] = await Promise.all([page.waitForEvent("download"), item.click()]);
  await download.saveAs(path);
  return JSON.parse(strFromU8(unzipSync(readFileSync(path))[PROJECT_CONFIG]));
}

async function openPurgeMode(page: Page) {
  await expect(purgeMode(page)).toBeVisible();
  await expect(purgeMode(page)).toBeEnabled();
  await purgeMode(page).click();
  const dialog = page.getByRole("dialog", {
    name: "Purge Mode Settings",
    exact: true,
  });
  await expect(dialog).toBeVisible();
  return dialog;
}

async function switchPrinter(page: Page, model: string, name: string) {
  await printer(page).click();
  await page.getByRole("option", { name: model, exact: true }).click();
  await expect(printer(page)).toHaveAttribute("title", name, {
    timeout: 60_000,
  });
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
}

test("A2L confirms Fast purge mode in the project and discards a cancelled choice", async ({ page }, info) => {
  await startProject(page);
  let dialog = await openPurgeMode(page);
  await expect(dialog.getByRole("radio", { name: "Standard", exact: true })).toBeChecked();
  await dialog.getByRole("radio", { name: "Fast", exact: true }).check();
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  const cancelled = await saveProject(page, info.outputPath("cancelled.3mf"));
  expect(cancelled.prime_volume_mode).toBe("Default");

  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(status(page)).toContainText("Slice complete", {
    timeout: 120_000,
  });
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  dialog = await openPurgeMode(page);
  await expect(dialog.getByRole("radio", { name: "Standard", exact: true })).toBeChecked();
  await dialog.getByRole("radio", { name: "Fast", exact: true }).check();
  await dialog.getByRole("button", { name: "Confirm", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(status(page)).toHaveText("Ready to slice");

  const fastPath = info.outputPath("fast.3mf");
  const fast = await saveProject(page, fastPath);
  expect(fast.prime_volume_mode).toBe("Fast");
  await openProject(page, fastPath);
  dialog = await openPurgeMode(page);
  await expect(dialog.getByRole("radio", { name: "Fast", exact: true })).toBeChecked();
});

test("switching from an A2L Fast project to a P1S saves Standard purge mode", async ({ page }, info) => {
  await startProject(page);
  const sourcePath = info.outputPath("source.3mf");
  const source = await saveProject(page, sourcePath);
  const entries = unzipSync(readFileSync(sourcePath));
  entries[PROJECT_CONFIG] = strToU8(JSON.stringify({ ...source, prime_volume_mode: "Fast" }));
  const fastPath = info.outputPath("opened-fast.3mf");
  writeFileSync(fastPath, zipSync(entries));
  await openProject(page, fastPath);
  expect((await saveProject(page, info.outputPath("before-switch.3mf"))).prime_volume_mode).toBe("Fast");

  await switchPrinter(page, p1s, p1sPreset);
  await expect(purgeMode(page)).toHaveCount(0);
  const switched = await saveProject(page, info.outputPath("switched.3mf"));
  expect(switched.printer_settings_id).toBe(p1sPreset);
  expect(switched.prime_volume_mode).toBe("Default");

  await switchPrinter(page, a2l, a2lPreset);
  await expect(
    (await openPurgeMode(page)).getByRole("radio", {
      name: "Standard",
      exact: true,
    }),
  ).toBeChecked();
});

for (const [model, preset, visible] of [
  [a2l, a2lPreset, true],
  [p1s, p1sPreset, false],
] as const) {
  test(`switching an H2C Saving project to ${model} saves Standard purge mode`, async ({ page }, info) => {
    await startProject(page, h2cPreset);
    const sourcePath = info.outputPath("source.3mf");
    const source = await saveProject(page, sourcePath);
    expect(source.extruder_max_nozzle_count).toEqual(["1", "6"]);
    const entries = unzipSync(readFileSync(sourcePath));
    entries[PROJECT_CONFIG] = strToU8(JSON.stringify({ ...source, prime_volume_mode: "Saving" }));
    const savingPath = info.outputPath("opened-saving.3mf");
    writeFileSync(savingPath, zipSync(entries));
    await openProject(page, savingPath);
    const before = await saveProject(page, info.outputPath("before-switch.3mf"));
    expect(before.printer_settings_id).toBe(h2cPreset);
    expect(before.prime_volume_mode).toBe("Saving");
    const shownBefore = await purgeMode(page).count();

    await switchPrinter(page, model, preset);
    const switched = await saveProject(page, info.outputPath("switched.3mf"));
    expect(switched.printer_settings_id).toBe(preset);
    expect(switched.prime_volume_mode).toBe("Default");
    expect(shownBefore).toBe(1);
    if (visible) await expect(purgeMode(page)).toBeVisible();
    else await expect(purgeMode(page)).toHaveCount(0);
  });
}

test("H2C confirms Prime Saving in the project and discards cancelled choices", async ({ page }, info) => {
  await startProject(page, h2cPreset);
  const standard = (dialog: Locator) => dialog.getByRole("radio", { name: "Standard", exact: true });
  const saving = (dialog: Locator) => dialog.getByRole("radio", { name: "Prime Saving", exact: true });
  let dialog = await openPurgeMode(page);
  await expect(dialog.getByRole("radio")).toHaveCount(2);
  await expect(standard(dialog)).toBeChecked();
  await saving(dialog).check();
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect((await saveProject(page, info.outputPath("cancelled-saving.3mf"))).prime_volume_mode).toBe("Default");

  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(status(page)).toContainText("Slice complete", {
    timeout: 120_000,
  });
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  dialog = await openPurgeMode(page);
  await expect(standard(dialog)).toBeChecked();
  await saving(dialog).check();
  await dialog.getByRole("button", { name: "Confirm", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(status(page)).toHaveText("Ready to slice");
  const savingPath = info.outputPath("confirmed-saving.3mf");
  expect((await saveProject(page, savingPath)).prime_volume_mode).toBe("Saving");

  dialog = await openPurgeMode(page);
  await expect(saving(dialog)).toBeChecked();
  await standard(dialog).check();
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect((await saveProject(page, info.outputPath("cancelled-standard.3mf"))).prime_volume_mode).toBe("Saving");

  await openProject(page, savingPath);
  dialog = await openPurgeMode(page);
  await expect(saving(dialog)).toBeChecked();
  await standard(dialog).check();
  await dialog.getByRole("button", { name: "Confirm", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect((await saveProject(page, info.outputPath("confirmed-standard.3mf"))).prime_volume_mode).toBe("Default");
});

// Filament preset drafts apply per preset name, not per slot index: A/B/A edits slots 1 and 3 only;
// H2D edits each filament preset separately. Browser G-code compared whole with Native --slice 0.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { normalize } from "./orcaGcode";
import { expectNative } from "./presetDraftNative";
import { openProject, saveProject, slicePlate, status } from "./mixedFilamentProject";
import { choose } from "./presetSliceHelpers";

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/preset-draft-slots/`;
const H2D_FIXTURE = `${root}tests/parity/master-extruder-id/stock-right-only.3mf`;
const CONFIG = "Metadata/project_settings.config";

async function openFilamentSettings(page: Page, slot: number) {
  const direct = page.getByRole("button", { name: `Edit filament ${slot} settings`, exact: true });
  if ((await direct.count()) > 0) {
    await direct.click();
    return;
  }
  await page.getByRole("button", { name: `Filament ${slot} actions`, exact: true }).click();
  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
}

async function expertMode(page: Page) {
  const switcher = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await switcher.boundingBox())!;
  await switcher.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(switcher).toHaveAttribute("aria-valuetext", "Expert settings");
}

async function editDensity(page: Page, slot: number, value: string) {
  await openFilamentSettings(page, slot);
  const dialog = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await dialog.getByRole("tab", { name: "Filament", exact: true }).click();
  const density = dialog.getByRole("textbox", { name: "filament_density", exact: true });
  await density.fill(value);
  await density.blur();
  await expect(density).toHaveValue(value);
  await dialog.locator("button.close").first().click();
  await expect(dialog).toHaveCount(0);
}

const densityLine = (gcode: string) => gcode.match(/^; filament_density = (.+)$/m)?.[1]?.trim();

test("A/B/A edits the A slots only and matches Native --slice 0 on the saved project", async ({ page }) => {
  test.setTimeout(600_000);
  mkdirSync(artifacts, { recursive: true });
  const work = `${artifacts}aba/`;
  mkdirSync(work, { recursive: true });
  const input = `${work}input.3mf`;
  const entries = unzipSync(readFileSync(`${root}tests/parity/mixed-filament-runtime/physical-control.3mf`));
  const config = JSON.parse(strFromU8(entries[CONFIG])) as Record<string, unknown>;
  config.filament_settings_id = ["Bambu PLA Basic @BBL X1C", "Bambu PLA Matte @BBL X1C", "Bambu PLA Basic @BBL X1C"];
  entries[CONFIG] = strToU8(JSON.stringify(config, null, 4));
  writeFileSync(input, zipSync(entries));
  await openProject(page, input);
  await expertMode(page);
  await editDensity(page, 1, "1.4");
  const saved = `${work}saved.3mf`;
  const savedConfig = await saveProject(page, saved);
  expect(savedConfig.filament_density).toEqual(["1.4", "1.32", "1.4"]);
  await openProject(page, saved);
  const capture = `${work}plate_1.gcode`;
  const gcode = await slicePlate(page, capture);
  expect(densityLine(gcode)).toBe("1.4,1.32,1.4");
  await expectNative(capture, saved, work);
});

test("editing the density in slots 2 and 3 writes the whole vector of each preset", async ({ page }) => {
  test.setTimeout(600_000);
  mkdirSync(artifacts, { recursive: true });
  const work = `${artifacts}aba23/`;
  mkdirSync(work, { recursive: true });
  const input = `${work}input.3mf`;
  const entries = unzipSync(readFileSync(`${root}tests/parity/mixed-filament-runtime/physical-control.3mf`));
  const config = JSON.parse(strFromU8(entries[CONFIG])) as Record<string, unknown>;
  config.filament_settings_id = ["Bambu PLA Basic @BBL X1C", "Bambu PLA Matte @BBL X1C", "Bambu PLA Basic @BBL X1C"];
  entries[CONFIG] = strToU8(JSON.stringify(config, null, 4));
  writeFileSync(input, zipSync(entries));
  await openProject(page, input);
  await expertMode(page);
  await editDensity(page, 2, "1.4");
  await editDensity(page, 3, "1.37");
  const saved = `${work}saved.3mf`;
  const savedConfig = await saveProject(page, saved);
  expect(savedConfig.filament_density).toEqual(["1.37", "1.4", "1.37"]);
  await openProject(page, saved);
  const capture = `${work}plate_1.gcode`;
  const gcode = await slicePlate(page, capture);
  expect(densityLine(gcode)).toBe("1.37,1.4,1.37");
  await expectNative(capture, saved, work);
});

test("H2D edits each filament preset separately and matches Native --slice 0 on the saved project", async ({
  page,
}) => {
  test.setTimeout(600_000);
  mkdirSync(artifacts, { recursive: true });
  const work = `${artifacts}h2d/`;
  mkdirSync(work, { recursive: true });
  const input = `${work}input.3mf`;
  const entries = unzipSync(readFileSync(H2D_FIXTURE));
  const config = JSON.parse(strFromU8(entries[CONFIG])) as Record<string, unknown>;
  config.master_extruder_id = "2";
  entries[CONFIG] = strToU8(JSON.stringify(config));
  writeFileSync(input, zipSync(entries));
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(input);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
  await expertMode(page);
  await editDensity(page, 1, "1.4");
  await editDensity(page, 2, "1.37");
  const saved = `${work}saved.3mf`;
  const savedConfig = await saveProject(page, saved);
  expect(savedConfig.filament_density).toEqual(["1.4", "1.37"]);
  await openProject(page, saved);
  const capture = `${work}plate_1.gcode`;
  const gcode = await slicePlate(page, capture);
  expect(densityLine(gcode)).toBe("1.4,1.37");
  await expectNative(capture, saved, work);
});

for (const [printer, ...filaments] of [
  [
    "Bambu Lab X1 Carbon",
    "Bambu PLA Basic @BBL X1C",
    "Bambu PETG HF @BBL X1C",
    "Bambu ABS @BBL X1C",
    "Bambu PLA Matte @BBL X1C",
  ],
  [
    "Bambu Lab H2D",
    "Bambu PLA Basic @BBL H2D",
    "Bambu PETG HF @BBL H2D 0.4 nozzle",
    "Bambu ABS @BBL H2D",
    "Bambu PLA Matte @BBL H2D",
  ],
]) {
  test(`a new project on ${printer} gives every slot its own filament's values, also after opening it again`, async ({
    page,
  }) => {
    test.setTimeout(600_000);
    const work = `${artifacts}new-${printer.split(" ").at(-1)}/`;
    mkdirSync(work, { recursive: true });
    await openProject(page, `${root}tests/parity/cube10.stl`);
    await choose(page, "Printer preset", "System presets", printer);
    for (const [index, filament] of filaments.entries()) {
      const name = `Filament ${index + 1} preset`;
      if (index > 0) await page.getByRole("button", { name: "Add one filament", exact: true }).click();
      await page.getByRole("button", { name, exact: true }).click();
      await page
        .getByRole("listbox", { name, exact: true })
        .getByRole("option", { name: filament, exact: true })
        .click();
      await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
    }
    await page.getByRole("button", { name: "Edit filament for cube10.stl", exact: true }).click();
    await page.getByRole("menuitemradio", { name: "Filament 4", exact: true }).click();
    const capture = `${work}plate_1.gcode`;
    const gcode = await slicePlate(page, capture);
    const saved = `${work}saved.3mf`;
    await saveProject(page, saved);
    await expectNative(capture, saved, work);
    await openProject(page, saved);
    const opened = await slicePlate(page, `${work}opened.gcode`);
    expect(normalize(opened, "Ares")).toBe(normalize(gcode, "Ares"));
  });
}

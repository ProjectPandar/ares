import { mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { strToU8, zipSync } from "fflate";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { importPresets } from "./importPresets";

const root = fileURLToPath(new URL("../../", import.meta.url));
const cube = `${root}tests/parity/cube10.stl`;
const work = `${root}target/web-e2e/preset-row-order/`;
const printer = (page: Page) => page.getByRole("button", { name: "Printer preset", exact: true });
const process = (page: Page) => page.getByTestId("process-settings");
const bundle = (name: string, presets: Record<string, unknown>) => {
  mkdirSync(work, { recursive: true });
  const entries: Record<string, Uint8Array> = {};
  const printerConfig: string[] = [];
  for (const [presetName, preset] of Object.entries(presets)) {
    entries[`printer/${presetName}.json`] = strToU8(JSON.stringify(preset, null, 4));
    printerConfig.push(`printer/${presetName}.json`);
  }
  entries["bundle_structure.json"] = strToU8(
    JSON.stringify({
      bundle_id: `offline_${name}_20270102000000`,
      bundle_type: "printer config bundle",
      filament_config: [],
      printer_config: printerConfig,
      printer_preset_name: Object.keys(presets)[0],
      process_config: [],
      version: "",
    }),
  );
  const path = `${work}${name}.orca_printer`;
  writeFileSync(path, zipSync(entries));
  return path;
};
const treeTexts = async (dialog: Locator) =>
  dialog.locator(".unsaved-page, .unsaved-group, .unsaved-row").evaluateAll((rows) =>
    rows.map((row) => ({
      kind: row.classList.contains("unsaved-page") ? "page" : row.classList.contains("unsaved-group") ? "group" : "row",
      label: row.querySelector(".unsaved-label")?.textContent ?? "",
    })),
  );

test.use({ firstRunConfig: false });

test("compare window rows follow settings tab order, extruder 2 and motion ability values", async ({ page }) => {
  test.setTimeout(300_000);
  await page.addInitScript((config) => localStorage.setItem("ares.config", JSON.stringify(config)), {
    ...FIRST_RUN_CONFIG,
    installedPrinters: { BBL: { "Bambu Lab X1 Carbon": ["0.4"] } },
    installedFilaments: ["Bambu PLA Basic @BBL X1C"],
    printer: "Bambu Lab X1 Carbon 0.4 nozzle",
    printers: {
      "Bambu Lab X1 Carbon 0.4 nozzle": {
        filaments: ["Bambu PLA Basic @BBL X1C"],
        process: "0.20mm Standard @BBL X1C",
        bedType: "Textured PEI Plate",
      },
    },
    developerMode: true,
  });
  await page.goto("/#/prepare");
  await expect(page.getByTestId("process-settings")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(cube);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const common = {
    from: "User",
    inherits: "Bambu Lab X1 Carbon 0.4 nozzle",
    is_custom_defined: "0",
    version: "2.5.5.0",
    nozzle_diameter: ["0.4"],
    printer_extruder_id: ["1", "1"],
    printer_extruder_variant: ["Direct Drive Standard", "Direct Drive High Flow"],
    extruder_variant_list: ["Direct Drive Standard,Direct Drive High Flow"],
  };
  await importPresets(
    page,
    bundle("Order", {
      "Order A": {
        ...common,
        printer_settings_id: "Order A",
        name: "Order A",
        printable_height: "220",
        retraction_length: ["0.8", "0.8"],
        machine_max_acceleration_x: ["20000", "12000", "20000", "12000"],
      },
      "Order B": {
        ...common,
        printer_settings_id: "Order B",
        name: "Order B",
        printable_height: "229",
        retraction_length: ["0.8", "0.9"],
        machine_max_acceleration_x: ["21000", "13000", "20000", "12000"],
      },
    }),
  );
  const mode = page.getByRole("slider", { name: "Settings mode" });
  const modeBox = (await mode.boundingBox())!;
  await mode.click({ position: { x: (modeBox.width * 5) / 6, y: modeBox.height / 2 } });
  await expect(mode).toHaveAttribute("aria-valuetext", "Expert settings");
  await page.getByTestId("sidebar").getByRole("button", { name: "Compare presets", exact: true }).click();
  const box = page.getByRole("dialog", { name: "Compare presets", exact: true });
  await expect(box).toBeVisible();
  const pick = async (combo: string, option: string) => {
    await box.getByRole("button", { name: combo, exact: true }).click();
    await box
      .getByRole("listbox", { name: combo, exact: true })
      .getByRole("option", { name: option, exact: true })
      .click();
  };
  await pick("Left printer preset", "Order A");
  await expect(box.getByText('"Order A" vs "Bambu Lab X1 Carbon 0.4 nozzle"', { exact: true })).toBeVisible({
    timeout: 30_000,
  });
  await pick("Right printer preset", "Order B");
  await expect(box.getByText('"Order A" vs "Order B"', { exact: true })).toBeVisible({ timeout: 30_000 });
  await expect(box).toHaveAttribute("aria-busy", "false");
  const labels = await box.locator(".compare-page, .compare-group, .compare-option").evaluateAll((rows) =>
    rows.map((row) => ({
      kind: row.classList.contains("compare-page") ? "page" : row.classList.contains("compare-group") ? "group" : "row",
      label:
        (row.classList.contains("compare-option")
          ? row.querySelector(".compare-label")
          : row.querySelector(".compare-toggle span:last-child")
        )?.textContent ?? "",
    })),
  );
  expect(labels).toEqual([
    { kind: "page", label: "Basic information" },
    { kind: "group", label: "Printable space" },
    { kind: "row", label: "Printable height" },
    { kind: "page", label: "Extruder 2" },
    { kind: "group", label: "Retraction" },
    { kind: "row", label: "Retraction Length" },
    { kind: "page", label: "Motion ability" },
    { kind: "group", label: "Acceleration limitation" },
    { kind: "row", label: "Maximum acceleration X" },
    { kind: "row", label: "Maximum acceleration X" },
  ]);
  const values = await box
    .locator(".compare-option")
    .evaluateAll((rows) =>
      rows.map((row) => [
        row.querySelector(".compare-old")?.textContent ?? "",
        row.querySelector(".compare-new")?.textContent ?? "",
      ]),
    );
  expect(values.slice(1)).toEqual([
    ["0.8", "0.9"],
    ["20000", "21000"],
    ["12000", "13000"],
  ]);
});

test("unsaved changes window lists second extruder, motion rows and unknown keys in order", async ({ page }) => {
  test.setTimeout(300_000);
  await page.addInitScript((config) => localStorage.setItem("ares.config", JSON.stringify(config)), {
    ...FIRST_RUN_CONFIG,
    installedPrinters: { BBL: { "Bambu Lab X1 Carbon": ["0.4"] } },
    installedFilaments: ["Bambu PLA Basic @BBL X1C"],
    printer: "Bambu Lab X1 Carbon 0.4 nozzle",
    printers: {
      "Bambu Lab X1 Carbon 0.4 nozzle": {
        filaments: ["Bambu PLA Basic @BBL X1C"],
        process: "0.20mm Standard @BBL X1C",
        bedType: "Textured PEI Plate",
      },
    },
    developerMode: true,
  });
  await page.goto("/#/prepare");
  await expect(printer(page)).toHaveAttribute("title", "Bambu Lab X1 Carbon 0.4 nozzle", { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(cube);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await importPresets(
    page,
    bundle("Order Printer", {
      "Order Printer": {
        from: "User",
        inherits: "Bambu Lab X1 Carbon 0.4 nozzle",
        is_custom_defined: "0",
        name: "Order Printer",
        printer_settings_id: "Order Printer",
        version: "2.5.5.0",
        nozzle_diameter: ["0.4"],
        printer_extruder_id: ["1"],
        printer_extruder_variant: ["Direct Drive Standard"],
        extruder_variant_list: ["Direct Drive Standard"],
        retraction_length: ["0.8"],
        machine_max_acceleration_x: ["20000", "12000"],
        extruder_colour: ["#FF0000"],
      },
    }),
  );
  await printer(page).click();
  await page
    .getByRole("listbox", { name: "Printer preset", exact: true })
    .getByRole("group", { name: "User presets", exact: true })
    .getByRole("option", { name: "Order Printer", exact: true })
    .click();
  await expect(printer(page)).toHaveAttribute("title", "Order Printer", { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  const mode = page.getByRole("slider", { name: "Settings mode" });
  const modeBox = (await mode.boundingBox())!;
  await mode.click({ position: { x: modeBox.width / 2, y: modeBox.height / 2 } });
  await expect(mode).toHaveAttribute("aria-valuetext", "Advanced settings");
  await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  const settings = page.getByRole("dialog", { name: "Printer settings", exact: true });
  await expect(settings).toBeVisible();
  await settings.getByRole("tab", { name: "Motion ability", exact: true }).click();
  await settings.getByRole("tab", { name: "Multimaterial", exact: true }).click();
  const semm = settings.locator('input[data-option="single_extruder_multi_material"]');
  if ((await semm.count()) && (await semm.first().isChecked())) await semm.first().uncheck();
  const count = settings.locator('input[aria-label="extruders_count"]');
  await count.fill("2");
  await count.press("Enter");
  await expect(settings.getByRole("tab", { name: "Extruder 2", exact: true })).toBeVisible();
  await settings.getByRole("tab", { name: "Extruder 2", exact: true }).click();
  const retraction = settings.locator('input[data-option="retraction_length"]');
  await retraction.fill("0.9");
  await retraction.press("Enter");
  await settings.locator("header button.close").first().click();
  await expect(settings).toHaveCount(0);
  await printer(page).click();
  await page
    .getByRole("listbox", { name: "Printer preset", exact: true })
    .getByRole("group", { name: "System presets", exact: true })
    .getByRole("option", { name: "Bambu Lab X1 Carbon", exact: true })
    .click();
  const dialog = page.getByRole("dialog", { name: "Transfer or discard changes", exact: true });
  await expect(dialog).toBeVisible({ timeout: 10_000 });
  expect(await treeTexts(dialog)).toEqual([
    { kind: "page", label: "General" },
    { kind: "group", label: "Capabilities" },
    { kind: "row", label: "Extruder count" },
    { kind: "page", label: "Multimaterial" },
    { kind: "group", label: "Single extruder multi-material setup" },
    { kind: "row", label: "Single Extruder Multi Material" },
    { kind: "group", label: "Wipe tower" },
    { kind: "row", label: "Purge in prime tower" },
    { kind: "page", label: "Right Extruder" },
    { kind: "group", label: "Basic information" },
    { kind: "row", label: "Nozzle diameter" },
    { kind: "row", label: "Extruder printable height" },
    { kind: "group", label: "Layer height limits" },
    { kind: "row", label: "Min" },
    { kind: "row", label: "Max" },
    { kind: "group", label: "Position" },
    { kind: "row", label: "Extruder offset" },
    { kind: "page", label: "Extruder" },
    { kind: "group", label: "Retraction" },
    { kind: "row", label: "Retraction Length" },
    { kind: "page", label: "Others" },
    { kind: "group", label: "Others" },
    { kind: "row", label: "Default Nozzle Volume Type." },
    { kind: "row", label: "Extruder Color" },
    { kind: "row", label: "Type" },
    { kind: "row", label: "Extruder variant list" },
    { kind: "row", label: "Printer extruder id" },
    { kind: "row", label: "Printer's extruder variant" },
  ]);
});

test("sync window rows follow page, group and settings order between nozzles", async ({ page }) => {
  test.setTimeout(300_000);
  const filament = "Bambu PLA Basic @BBL H2D";
  const preset = "Bambu Lab H2D 0.4 nozzle";
  await page.addInitScript((config) => localStorage.setItem("ares.config", JSON.stringify(config)), {
    ...FIRST_RUN_CONFIG,
    installedPrinters: { BBL: { "Bambu Lab H2D": ["0.4"] } },
    installedFilaments: [filament],
    printer: preset,
    printers: { [preset]: { filaments: [filament], process: "0.20mm Standard @BBL H2D" } },
  });
  await page.goto("/#/prepare");
  await expect(printer(page)).toHaveAttribute("title", preset, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(cube);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const mode = page.getByRole("slider", { name: "Settings mode" });
  const modeBox = (await mode.boundingBox())!;
  await mode.click({ position: { x: modeBox.width / 2, y: modeBox.height / 2 } });
  await expect(mode).toHaveAttribute("aria-valuetext", "Advanced settings");
  const commit = async (field: Locator, text: string) => {
    await field.fill(text);
    await field.press("Enter");
  };
  await process(page).getByRole("tab", { name: "Speed", exact: true }).click();
  await commit(process(page).getByRole("textbox", { name: "outer_wall_speed", exact: true }), "150");
  await commit(process(page).getByRole("textbox", { name: "inner_wall_speed", exact: true }), "160");
  await process(page).getByRole("button", { name: "Synchronize parameters", exact: true }).click();
  const ask = page.getByRole("dialog", { name: "Modify parameters of right nozzle", exact: true });
  await expect(ask).toBeVisible();
  expect(await treeTexts(ask)).toEqual([
    { kind: "page", label: "Speed" },
    { kind: "group", label: "Other layers speed" },
    { kind: "row", label: "Outer wall" },
    { kind: "row", label: "Inner wall" },
  ]);
  await expect(ask.locator("thead th")).toContainText(["Settings", "Left SF", "Right SF"]);
  await ask.getByRole("button", { name: "No", exact: true }).click();
  await expect(ask).toHaveCount(0);
});

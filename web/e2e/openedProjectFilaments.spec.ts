import { readFileSync, writeFileSync } from "node:fs";
import { basename } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { downloadProject } from "./saveProjectSupport";
import { importPresets } from "./importPresets";

test.use({ firstRunConfig: false });

const root = fileURLToPath(new URL("../../", import.meta.url));
const SINGLE = `${root}tests/parity/planar-cut/clone-single.3mf`;
const repeated = (value: string, count: number, separator = ",") =>
  Array.from({ length: count }, () => value).join(separator);

test("an opened modified U1 project grows its filament list to four and keeps the window's per-slot options", async ({
  page,
}) => {
  await page.addInitScript((config) => {
    if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
  }, FIRST_RUN_CONFIG);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(SINGLE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  const browser = await (await download.createReadStream()).toArray();
  const gcode = Buffer.concat(browser).toString("utf8");
  expect(gcode.match(/^T0$/gm)).toHaveLength(4);
  expect(gcode).toContain("; nozzle_volume_type = Standard,Standard,Standard,Standard\n");
  const name = '"Generic PETG @U1 0.4 nozzle(clone-single.3mf)"';
  expect(gcode).toContain(`; filament_settings_id = ${Array.from({ length: 4 }, () => name).join(";")}\n`);
  expect(gcode).toContain(`; filament_density = ${repeated("1.27", 16)}\n`);
  expect(gcode).toContain(`; filament_diameter = ${repeated("1.75", 16)}\n`);
  expect(gcode).toContain(`; filament_type = ${repeated("PETG", 16, ";")}\n`);
  expect(gcode).toContain("; extruder_ams_count = 1#0|4#0;1#0|4#0\n");
  const matrix = Array.from({ length: 4 }, (_, nozzle) => {
    const volume = nozzle === 0 ? "84" : "280";
    return Array.from({ length: 16 }, (_cell, cell) => (cell % 5 === 0 ? "0" : volume)).join(",");
  }).join(",");
  expect(gcode).toContain(`; flush_volumes_matrix = ${matrix}\n`);
  expect(gcode.match(/^; filament end gcode$/gm)?.length ?? 0).toBeGreaterThan(4);
});

const configLine = (gcode: string, key: string) => new RegExp(`^; ${key} = (.*)$`, "m").exec(gcode)?.[1] ?? "";
const filamentLengths = (gcode: string) => ({
  filament_settings_id: configLine(gcode, "filament_settings_id").split(";").length,
  filament_colour: configLine(gcode, "filament_colour").split(";").length,
  flush_volumes_matrix: configLine(gcode, "flush_volumes_matrix").split(",").length,
});
async function openSingle(page: Page) {
  await page.addInitScript((config) => {
    if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
  }, FIRST_RUN_CONFIG);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(SINGLE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}
async function sliceGcode(page: Page) {
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  const chunks: Buffer[] = [];
  for await (const chunk of await download.createReadStream()) chunks.push(Buffer.from(chunk));
  return Buffer.concat(chunks).toString("utf8");
}

test("an opened one-filament project keeps the grown filament arrays after a process edit", async ({ page }) => {
  test.setTimeout(240_000);
  await openSingle(page);
  const before = filamentLengths(await sliceGcode(page));
  const layerHeight = page.getByRole("textbox", { name: "layer_height", exact: true });
  await layerHeight.fill("0.12");
  await layerHeight.press("Enter");
  const after = filamentLengths(await sliceGcode(page));
  expect(after).toEqual(before);
});

test("an opened one-filament project keeps the grown filament arrays after a filament edit", async ({ page }) => {
  test.setTimeout(240_000);
  await openSingle(page);
  const before = filamentLengths(await sliceGcode(page));
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await dialog.getByRole("tab", { name: "Filament", exact: true }).click();
  const diameter = dialog.getByRole("textbox", { name: "filament_diameter", exact: true });
  await diameter.fill("1.70");
  await diameter.press("Enter");
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  const after = filamentLengths(await sliceGcode(page));
  expect(after).toEqual(before);
});

test("an X2D project opened under another printer family takes the default flow types", async ({ page }, info) => {
  const entries = unzipSync(readFileSync(`${root}tests/parity/preheat-normal-move-durations/x2d-two-prisms.3mf`));
  const settings = "Metadata/project_settings.config";
  entries[settings] = strToU8(
    JSON.stringify({ ...JSON.parse(strFromU8(entries[settings])), nozzle_volume_type: ["High Flow", "Standard"] }),
  );
  const project = info.outputPath("x2d-high-flow.3mf");
  writeFileSync(project, zipSync(entries));
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
    },
    {
      ...FIRST_RUN_CONFIG,
      installedPrinters: { BBL: { "Bambu Lab X2D": ["0.4"], "Bambu Lab P1S": ["0.4"] } },
      installedFilaments: ["Bambu PLA Basic @BBL X2D 0.4 nozzle", "Bambu PLA Basic @BBL P1S 0.4 nozzle"],
      printer: "Bambu Lab P1S 0.4 nozzle",
      printers: { "Bambu Lab P1S 0.4 nozzle": { filaments: [], process: "0.20mm Standard @BBL X1C" } },
    },
  );
  await page.goto("/#/prepare");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  await download.saveAs(info.outputPath("x2d.gcode"));
  const gcode = readFileSync(info.outputPath("x2d.gcode"), "utf8");
  expect(gcode).toContain("; nozzle_volume_type = Standard,Standard\n");
});

function twoFilamentProject(): Uint8Array {
  const entries = unzipSync(readFileSync(SINGLE));
  const key = "Metadata/project_settings.config";
  const config = JSON.parse(strFromU8(entries[key])) as Record<string, unknown>;
  const repo = fileURLToPath(new URL("../../", import.meta.url));
  const quoted = (path: string) =>
    new Set([...readFileSync(`${repo}${path}`, "utf8").matchAll(/"([^"]+)"/g)].map((match) => match[1]));
  const filamentKeys = quoted("crates/ares-core/src/profiles/project_refresh/keys/filament.rs");
  const variantSource = readFileSync(`${repo}crates/ares-core/src/options/registry/key_lists.rs`, "utf8");
  const variantBlock = /const FILAMENT_OPTIONS_WITH_VARIANT_KEYS:[^=]+= &\[([\s\S]*?)\];/.exec(variantSource)![1];
  const variantKeys = new Set([...variantBlock.matchAll(/"([^"]+)"/g)].map((match) => match[1]));
  const projectKeys = new Set([
    "filament_colour",
    "filament_multi_colour",
    "filament_colour_type",
    "filament_ids",
    "filament_settings_id",
    "filament_map",
    "filament_nozzle_map",
    "filament_volume_map",
    "filament_is_mixed",
    "filament_mixed_components",
    "filament_mixed_sublayer_ratios",
    "filament_mixed_gradient",
    "filament_mixed_gradient_range",
    "filament_mixed_gradient_curve",
    "filament_mixed_gradient_per_part",
    "filament_self_index",
    "filament_extruder_variant",
  ]);
  const two = { ...config };
  for (const [name, value] of Object.entries(config)) {
    if (!Array.isArray(value)) continue;
    if (name === "filament_self_index") two[name] = ["1", "1", "2", "2"];
    else if (variantKeys.has(name)) two[name] = [...value, ...value];
    else if (name === "filament_extruder_variant") two[name] = [...value, ...value];
    else if (
      (filamentKeys.has(name) || projectKeys.has(name) || name.startsWith("filament_dev_")) &&
      value.length === 1
    )
      two[name] = [value[0], value[0]];
  }
  Object.assign(two, {
    filament_settings_id: ["Generic PETG @U1 0.4 nozzle", "Generic PLA @U1 0.4 nozzle"],
    filament_colour: ["#F2754E", "#00FF00"],
    filament_multi_colour: ["#F2754E", "#00FF00"],
    filament_colour_type: ["1", "1"],
    filament_ids: ["", ""],
    filament_type: ["PETG", "PLA"],
    filament_density: ["1.25", "1.30"],
    filament_diameter: ["1.75", "1.75"],
    filament_vendor: ["Snapmaker", "Snapmaker"],
    filament_map: ["1", "1"],
    filament_nozzle_map: ["0", "0"],
    filament_volume_map: ["0", "0"],
    filament_is_mixed: ["0", "0"],
    different_settings_to_system: ["", "", "", ""],
    inherits_group: ["", "", "", ""],
    compatible_machine_expression_group: ["", "", "", ""],
    compatible_process_expression_group: ["", ""],
  });
  delete (two as Record<string, unknown>).filament_dev_value_count;
  entries[key] = strToU8(JSON.stringify(two));
  return zipSync(entries);
}

async function savedConfig(page: Page, path: string) {
  await downloadProject(page, "Save Project as…", path, basename(path));
  return JSON.parse(strFromU8(unzipSync(readFileSync(path))["Metadata/project_settings.config"])) as Record<
    string,
    unknown
  >;
}

test("an opened two-filament U1 project keeps one value per slot and copies the last preset and first colour", async ({
  page,
}, info) => {
  const project = info.outputPath("u1-two.3mf");
  writeFileSync(project, twoFilamentProject());
  await page.addInitScript((config) => {
    if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
  }, FIRST_RUN_CONFIG);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const saved = await savedConfig(page, info.outputPath("saved.3mf"));
  expect(saved.filament_colour).toEqual(["#F2754E", "#00FF00", "#F2754E", "#F2754E"]);
  expect(saved.filament_settings_id).toEqual([
    "Generic PETG @U1 0.4 nozzle(u1-two.3mf)",
    "Generic PLA @U1 0.4 nozzle(u1-two.3mf)",
    "Generic PLA @U1 0.4 nozzle(u1-two.3mf)",
    "Generic PLA @U1 0.4 nozzle(u1-two.3mf)",
  ]);
  expect(saved.filament_density).toEqual(["1.25", "1.3", "1.3", "1.3"]);
  expect(saved.filament_diameter).toEqual(["1.75", "1.75", "1.75", "1.75"]);
  expect(saved.filament_type).toEqual(["PETG", "PLA", "PLA", "PLA"]);
  expect(saved.filament_vendor).toEqual(["Snapmaker", "Snapmaker", "Snapmaker", "Snapmaker"]);
  expect(saved.filament_self_index).toEqual(["1", "1", "2", "2", "3", "3", "4", "4"]);
  expect(saved.filament_extruder_variant).toHaveLength(8);
  expect(saved.extruder_ams_count).toEqual(["1#0|4#0", "1#0|4#0"]);
});

test("an X2D Auto For Flush project with five colours keeps the window's empty AMS counts and map", async ({
  page,
}, info) => {
  const entries = unzipSync(
    readFileSync(
      `${root}tests/parity/filament-group-flush-mechanisms/x2d_pla_five_filaments_equal_cost_first_assignment.3mf`,
    ),
  );
  const config = "Metadata/project_settings.config";
  entries[config] = strToU8(JSON.stringify({ ...JSON.parse(strFromU8(entries[config])), extruder_ams_count: [] }));
  const project = info.outputPath("x2d-five.3mf");
  writeFileSync(project, zipSync(entries));
  await page.addInitScript(
    (stored) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(stored));
    },
    {
      ...FIRST_RUN_CONFIG,
      installedPrinters: { BBL: { "Bambu Lab X2D": ["0.4"] } },
      installedFilaments: ["Bambu PLA Basic @BBL X2D 0.4 nozzle"],
      printer: "Bambu Lab X2D 0.4 nozzle",
    },
  );
  await page.goto("/#/prepare");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  const gcode = Buffer.concat(await (await download.createReadStream()).toArray()).toString("utf8");
  expect(gcode).toContain("; extruder_ams_count = 1#0|4#0;1#0|4#0\n");
  expect(gcode).toContain("; filament_map = 2,1,1,1,1\n");
});

test("a one-nozzle X1C project keeps the window's two empty AMS count tables", async ({ page }, info) => {
  const project = `${root}tests/parity/adaptive-cubic-bodies/x1c-stock.3mf`;
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
    },
    {
      ...FIRST_RUN_CONFIG,
      installedPrinters: { BBL: { "Bambu Lab X1 Carbon": ["0.4"] } },
      installedFilaments: ["Bambu PLA Basic @BBL X1C"],
      printer: "Bambu Lab X1 Carbon 0.4 nozzle",
    },
  );
  await page.goto("/#/prepare");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const saved = await savedConfig(page, info.outputPath("saved.3mf"));
  expect(saved.extruder_ams_count).toEqual(["1#0|4#0", "1#0|4#0"]);
});

function x2dProject(edit: Record<string, unknown>, name: string): string {
  const entries = unzipSync(readFileSync(`${root}tests/parity/preheat-normal-move-durations/x2d-two-prisms.3mf`));
  const config = "Metadata/project_settings.config";
  const settings = JSON.parse(strFromU8(entries[config])) as Record<string, unknown>;
  Object.assign(settings, edit);
  entries[config] = strToU8(JSON.stringify(settings));
  const path = `${root}target/web-e2e/zz730-${name}`;
  writeFileSync(path, zipSync(entries));
  return path;
}

async function sliceFlowTypes(page: Page): Promise<string> {
  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  const gcode = Buffer.concat(await (await download.createReadStream()).toArray()).toString("utf8");
  return /^; nozzle_volume_type = (.*)$/m.exec(gcode)![1];
}

test("opening an X2D 0.6 project while X2D 0.4 is selected resets its flow types", async ({ page }) => {
  const project = x2dProject(
    {
      printer_settings_id: "Bambu Lab X2D 0.6 nozzle",
      printer_model: "Bambu Lab X2D",
      printer_variant: "0.6",
      nozzle_diameter: ["0.6", "0.6"],
      filament_settings_id: ["Bambu PLA Basic @BBL X2D 0.6 nozzle", "Bambu PLA Basic @BBL X2D 0.6 nozzle"],
      nozzle_volume_type: ["High Flow", "Standard"],
    },
    "x2d-06.3mf",
  );
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
    },
    {
      ...FIRST_RUN_CONFIG,
      installedPrinters: { BBL: { "Bambu Lab X2D": ["0.4", "0.6"] } },
      installedFilaments: ["Bambu PLA Basic @BBL X2D 0.4 nozzle", "Bambu PLA Basic @BBL X2D 0.6 nozzle"],
      printer: "Bambu Lab X2D 0.4 nozzle",
    },
  );
  await page.goto("/#/prepare");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  expect(await sliceFlowTypes(page)).toBe("Standard,Standard");
});

test("opening an X2D project under a user copy of its base printer keeps the project flow types", async ({ page }) => {
  const version = (
    JSON.parse(readFileSync(`${root}OrcaSlicer/resources/profiles/BBL.json`, "utf8")) as { version: string }
  ).version;
  const user = `${root}target/web-e2e/zz730-x2d-user.json`;
  writeFileSync(
    user,
    JSON.stringify({
      type: "machine",
      name: "X2D user copy",
      from: "user",
      inherits: "Bambu Lab X2D 0.4 nozzle",
      version,
      printer_settings_id: "X2D user copy",
    }),
  );
  const project = x2dProject(
    { printer_model: "Bambu Lab X2D", nozzle_volume_type: ["High Flow", "Standard"] },
    "x2d-high.3mf",
  );
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
    },
    {
      ...FIRST_RUN_CONFIG,
      installedPrinters: { BBL: { "Bambu Lab X2D": ["0.4"] } },
      installedFilaments: ["Bambu PLA Basic @BBL X2D 0.4 nozzle"],
      printer: "Bambu Lab X2D 0.4 nozzle",
    },
  );
  await page.goto("/#/prepare");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  const printer = page.getByRole("button", { name: "Printer preset", exact: true });
  await expect(printer).toHaveAttribute("title", "Bambu Lab X2D 0.4 nozzle", { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await importPresets(page, user);
  await printer.click();
  await page
    .getByRole("listbox", { name: "Printer preset", exact: true })
    .getByRole("group", { name: "User presets", exact: true })
    .getByRole("option", { name: "X2D user copy", exact: true })
    .click();
  await expect(printer).toHaveAttribute("title", "X2D user copy", { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  const rightFlow = page.getByRole("combobox", { name: "Right Nozzle flow", exact: true });
  await rightFlow.selectOption("High Flow");
  const stored = await page.evaluate(
    () =>
      (JSON.parse(localStorage.getItem("ares.config")!) as { nozzleVolumeTypes: Record<string, string[]> })
        .nozzleVolumeTypes,
  );
  expect(stored).toEqual({ "Bambu Lab X2D 0.4 nozzle": ["Standard", "High Flow"] });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  expect(await sliceFlowTypes(page)).toBe("High Flow,Standard");
});

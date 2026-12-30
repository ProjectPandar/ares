import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";

const root = fileURLToPath(new URL("../../", import.meta.url));
const SINGLE = `${root}tests/parity/planar-cut/clone-single.3mf`;
const repeated = (value: string, count: number, separator = ",") =>
  Array.from({ length: count }, () => value).join(separator);

test("an opened modified U1 project grows its filament list to four and keeps the window's per-slot options", async ({
  page,
}) => {
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
    },
    {
      ...FIRST_RUN_CONFIG,
      installedPrinters: { Snapmaker: { "Snapmaker U1": ["0.4"] }, ...FIRST_RUN_CONFIG.installedPrinters },
      printer: "Snapmaker U1 (0.4 nozzle)",
    },
  );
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
  await page.getByRole("button", { name: "File", exact: true }).click();
  const item = page.getByRole("menuitem", { name: "Save Project", exact: true });
  await expect(item).toBeEnabled();
  const [download] = await Promise.all([page.waitForEvent("download"), item.click()]);
  await download.saveAs(path);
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
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
    },
    {
      ...FIRST_RUN_CONFIG,
      installedPrinters: { Snapmaker: { "Snapmaker U1": ["0.4"] }, ...FIRST_RUN_CONFIG.installedPrinters },
      printer: "Snapmaker U1 (0.4 nozzle)",
    },
  );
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

import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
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

import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { normalize } from "./orcaGcode";
import { platerExport, probedTowers, withoutCliGroups } from "./platerExport";
import { orcaPlateReference, runOrcaPlate, withGuiConfig } from "./platerOracle";
import { exportGcode } from "./presetSliceHelpers";
import { nativeSelection, presetSelectProbe } from "./presetSelectOracle";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const TOWER_FIXTURE = `${repositoryRoot}tests/parity/no-tower-timelapse-gate/x2d-no-tower-farthest-enabled.3mf`;
const REFERENCE = process.env.ARES_PARITY_LANE === "seeded" ? "seeded" : "official";
const PLATE = 1;

const combo = (page: Page, name: string) => page.getByRole("button", { name, exact: true });

function differingLines(native: string, browser: string) {
  const [left, right] = [native.split("\n"), browser.split("\n")];
  const cut = (line: string | undefined) => (line === undefined ? "(end)" : line.slice(0, 100));
  const found: string[] = [];
  for (let index = 0; index < Math.max(left.length, right.length) && found.length < 3; index += 1)
    if (left[index] !== right[index])
      found.push(`${index + 1} native ${cut(left[index])} / browser ${cut(right[index])}`);
  return found;
}

const configValue = (gcode: string, key: string) => gcode.match(new RegExp(`^; ${key} = (.*)$`, "m"))?.[1];

async function installBambuLab(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await combo(page, "Printer preset").click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
}

test("opening a project whose stored prime tower no longer fits reloads the fitted tower into the scene and slice", async ({
  page,
}, info) => {
  const probe = presetSelectProbe();
  const oracle = orcaPlateReference(REFERENCE);
  if (!probe || !oracle) test.skip();
  test.setTimeout(900_000);
  const directory = `${info.outputPath("")}/`;
  mkdirSync(directory, { recursive: true });
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  const selection = nativeSelection(probe!, `${directory}selection/`, TOWER_FIXTURE, ["BBL"]);
  const exported = platerExport(selection, TOWER_FIXTURE, `${directory}plater.3mf`);
  const work = `${mkdtempSync(`${tmpdir()}/ares-web-session-tower-`)}/`;
  runOrcaPlate(exported, PLATE, REFERENCE, work);
  const nativeGcode = readFileSync(`${work}plate_${PLATE}.gcode`, "utf8");
  const native = withGuiConfig(withoutCliGroups(normalize(nativeGcode, "OrcaSlicer")), selection, exported, REFERENCE);
  writeFileSync(`${directory}native.gcode`, native);

  await installBambuLab(page);
  await page.getByTestId("import-input").setInputFiles(TOWER_FIXTURE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const towers = await probedTowers(page);
  const [nativeX, nativeY] = [configValue(nativeGcode, "wipe_tower_x")!, configValue(nativeGcode, "wipe_tower_y")!];
  const first = (list: string) => Number(list.split(",")[0]);
  expect(Number(towers[0][0].toPrecision(6)), "scene tower x equals the original's fitted tower").toBe(first(nativeX));
  expect(Number(towers[1][0].toPrecision(6)), "scene tower y equals the original's fitted tower").toBe(first(nativeY));

  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 300_000 });
  const web = normalize(readFileSync(await exportGcode(page, directory), "utf8"), "Ares");
  writeFileSync(`${directory}browser.gcode`, web);
  expect(differingLines(native, web), "browser equals the original plater slice").toEqual([]);
  expect(errors).toEqual([]);
});

async function installVendor(page: Page, label: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await combo(page, "Printer preset").click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: label, exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
}

async function expectSessionSliceMatchesPlater(
  page: Page,
  info: { outputPath: (name: string) => string },
  fixture: string,
  vendor: string,
) {
  const probe = presetSelectProbe();
  const oracle = orcaPlateReference(REFERENCE);
  if (!probe || !oracle) return;
  test.setTimeout(900_000);
  const directory = `${info.outputPath("")}/`;
  mkdirSync(directory, { recursive: true });
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  const selection = nativeSelection(probe, `${directory}selection/`, fixture, [vendor]);
  const exported = platerExport(selection, fixture, `${directory}plater.3mf`);
  const work = `${mkdtempSync(`${tmpdir()}/ares-web-session-`)}/`;
  runOrcaPlate(exported, PLATE, REFERENCE, work);
  const nativeGcode = readFileSync(`${work}plate_${PLATE}.gcode`, "utf8");
  const native = withGuiConfig(withoutCliGroups(normalize(nativeGcode, "OrcaSlicer")), selection, exported, REFERENCE);
  writeFileSync(`${directory}native.gcode`, native);

  await installVendor(page, vendor === "BBL" ? "All Bambu Lab models" : `All ${vendor} models`);
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 300_000 });
  const web = normalize(readFileSync(await exportGcode(page, directory), "utf8"), "Ares");
  writeFileSync(`${directory}browser.gcode`, web);
  expect(differingLines(native, web), "browser equals the original plater slice").toEqual([]);
  expect(errors).toEqual([]);
}

const NOZZLE_FIXTURE = `${repositoryRoot}tests/parity/bbl-type1-tower/h2c-0.8-same-head.3mf`;

test("opening an H2C project seeds the nozzle inventory before slicing", async ({ page }, info) => {
  if (!presetSelectProbe() || !orcaPlateReference(REFERENCE)) test.skip();
  await expectSessionSliceMatchesPlater(page, info, NOZZLE_FIXTURE, "BBL");
});

const SELF_INDEX_FIXTURE = `${repositoryRoot}tests/parity/nozzle-reader-clearance/mixed.3mf`;

test("a malformed filament self-index table refuses at open like OrcaSlicer without trapping", async ({
  page,
}, info) => {
  const probe = presetSelectProbe();
  if (!probe) test.skip();
  test.setTimeout(300_000);
  const directory = `${info.outputPath("")}/`;
  mkdirSync(directory, { recursive: true });
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  expect(() => nativeSelection(probe!, `${directory}selection/`, SELF_INDEX_FIXTURE, ["BBL"])).toThrow(
    /vector::_M_fill_append/,
  );
  await installBambuLab(page);
  await page.getByTestId("import-input").setInputFiles(SELF_INDEX_FIXTURE);
  await expect(page.getByTestId("status")).toContainText(
    "Import failed: invalid configuration file: filament_self_index does not order filament_extruder_variant entries",
    { timeout: 60_000 },
  );
  expect(errors).toEqual([]);
});

const FLOAT_HEADER_FIXTURE = `${repositoryRoot}tests/parity/config-float-header/class.3mf`;

test("a Creality project with non-full float keys refreshes and slices like the original plater", async ({
  page,
}, info) => {
  if (!presetSelectProbe() || !orcaPlateReference(REFERENCE)) test.skip();
  await expectSessionSliceMatchesPlater(page, info, FLOAT_HEADER_FIXTURE, "Creality");
});

const BELT_VOLUME_FIXTURE = `${repositoryRoot}tests/parity/belt-placement/ir3-v2-grid-blocker-two-slots.3mf`;

test("a belt project with multi-volume objects slices through the session route", async ({ page }, info) => {
  if (!presetSelectProbe() || !orcaPlateReference(REFERENCE)) test.skip();
  await expectSessionSliceMatchesPlater(page, info, BELT_VOLUME_FIXTURE, "IdeaFormer");
});

const CROSSHATCH_FIXTURE = `${repositoryRoot}tests/parity/m400-priority/g4-dual-control.3mf`;
const ARC_FIXTURE = `${repositoryRoot}tests/parity/timelapse-object-exclusions/h2c-snapshot.3mf`;

test("a crosshatch project produces the original plater's bytes", async ({ page }, info) => {
  if (!presetSelectProbe() || !orcaPlateReference(REFERENCE)) test.skip();
  await expectSessionSliceMatchesPlater(page, info, CROSSHATCH_FIXTURE, "Creality");
});

test("an arc-fitting project produces the original plater's bytes", async ({ page }, info) => {
  if (!presetSelectProbe() || !orcaPlateReference(REFERENCE)) test.skip();
  await expectSessionSliceMatchesPlater(page, info, ARC_FIXTURE, "BBL");
});

const MANY_SLOTS_FIXTURE = `${repositoryRoot}tests/parity/belt-placement/ir3-v2-multipart-64-slots-slot1.3mf`;

test("a 64-slot belt project opens and slices on the session route", async ({ page }) => {
  test.setTimeout(900_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await installVendor(page, "All IdeaFormer models");
  await page.getByTestId("import-input").setInputFiles(MANY_SLOTS_FIXTURE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 300_000 });
  expect(errors).toEqual([]);
});

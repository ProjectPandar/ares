import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { normalize } from "./orcaGcode";
import { platerExport } from "./platerExport";
import { nativeSelection, presetSelectProbe } from "./presetSelectOracle";
import { choosePrinterOption, openPrinterOptions } from "./printerOptions";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const profiles = `${process.env.ORCA_SLICER_DIR ?? `${repositoryRoot}OrcaSlicer/`}/resources/profiles/`;
const artifacts = fileURLToPath(new URL("../../target/web-e2e/plate-nozzle/", import.meta.url));
// An X1 Carbon project on Cool Plate.
const PROJECT = `${repositoryRoot}tests/parity/adaptive-octree-spacing/baseline.3mf`;
const BED_TYPE = "Textured PEI Plate";

// PrintConfig.cpp:1086-1097: `curr_bed_type` values and labels, in BedType order (btPC = 1 ...).
const BED_TYPES = [
  ["Cool Plate", "Smooth Cool Plate"],
  ["Engineering Plate", "Engineering Plate"],
  ["High Temp Plate", "Smooth High Temp Plate"],
  ["Textured PEI Plate", "Textured PEI Plate"],
  ["Textured Cool Plate", "Textured Cool Plate"],
  ["Supertack Plate", "Cool Plate (SuperTack)"],
];

const readJson = (path: string) => JSON.parse(readFileSync(`${profiles}${path}`, "utf8"));
const combo = (page: Page, name: string) => page.getByRole("button", { name, exact: true });

/** A vendor's printers with resolved model, variant and default bed type, and its models' files. */
function vendorPrinters(vendor: string) {
  const index = readJson(`${vendor}.json`) as Record<string, { name: string; sub_path: string }[]>;
  const machines = new Map(
    index.machine_list.map(({ sub_path: path }) => {
      const machine = readJson(`${vendor}/${path}`) as Record<string, string>;
      return [machine.name, machine];
    }),
  );
  const field = (name: string, key: string): string | undefined =>
    machines.get(name)![key] ?? (machines.get(name)!.inherits ? field(machines.get(name)!.inherits, key) : undefined);
  const models = index.machine_model_list.map(
    ({ sub_path: path }) => readJson(`${vendor}/${path}`) as Record<string, string>,
  );
  return { machines, field, models };
}

/** Sidebar::reset_bed_type_combox_choices (Plater.cpp:2793-2835) and Preset::get_default_bed_type (Preset.cpp:966-993). */
function plateOracle(vendor: string, printer: string) {
  const { field, models } = vendorPrinters(vendor);
  const model = models.find(({ name }) => name === field(printer, "printer_model"))!;
  const unsupported = (model.not_support_bed_type ?? "").split(";");
  const labels = BED_TYPES.filter(([, label]) => !unsupported.includes(label)).map(([, label]) => label);
  const defaultBed = field(printer, "default_bed_type") ?? "";
  const key =
    defaultBed !== ""
      ? Number.parseInt(defaultBed, 10) > 0
        ? Number.parseInt(defaultBed, 10)
        : 3
      : ["BL-P001", "BL-P002", "C13"].includes(model.model_id)
        ? 1
        : 3;
  return { labels, selected: BED_TYPES[key - 1][1] };
}

async function install(page: Page, vendor: string) {
  await combo(page, "Printer preset").click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: `All ${vendor} models`, exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
}

async function chooseModel(page: Page, model: string) {
  await combo(page, "Printer preset").click();
  await page.getByRole("option", { name: model, exact: true }).click();
  await expect(combo(page, "Printer preset")).toHaveAttribute("title", new RegExp(`^${model}`));
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
}

/** A copy of the project whose project config holds `edit` (slice.spec.ts `orcaEditedGcode`). */
function editedProject(edit: Record<string, string | string[]>, filename = "edited.3mf") {
  const entries = unzipSync(readFileSync(PROJECT));
  const config = "Metadata/project_settings.config";
  entries[config] = strToU8(JSON.stringify({ ...JSON.parse(strFromU8(entries[config])), ...edit }));
  const path = `${artifacts}${filename}`;
  writeFileSync(path, zipSync(entries));
  return path;
}

/** Official OrcaSlicer slicing a project file. */
function orcaGcode(project: string) {
  const work = `${mkdtempSync(`${tmpdir()}/ares-web-plate-`)}/`;
  execFileSync(`${repositoryRoot}scripts/orca-parity.sh`, ["--slice", "0", "--outputdir", work, project], {
    cwd: work,
    stdio: ["ignore", "pipe", "pipe"],
  });
  const gcode = readFileSync(`${work}plate_1.gcode`, "utf8");
  writeFileSync(`${artifacts}native.gcode`, gcode);
  return normalize(gcode, "OrcaSlicer");
}

async function sliceAndExport(page: Page, name: string) {
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate" }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code" }).click(),
  ]);
  await download.saveAs(`${artifacts}${name}`);
  return readFileSync(`${artifacts}${name}`, "utf8");
}

/** Lines one G-code has more often than the other, counted by text. */
function lineDiff(a: string, b: string) {
  const count = (gcode: string) =>
    gcode
      .split("\n")
      .reduce((counts, line) => counts.set(line, (counts.get(line) ?? 0) + 1), new Map<string, number>());
  const [left, right] = [count(a), count(b)];
  const extra = (from: Map<string, number>, to: Map<string, number>) =>
    [...from]
      .filter(([line, n]) => n > (to.get(line) ?? 0))
      .map(([line, n]) => `${line} (x${n - (to.get(line) ?? 0)})`);
  return { orcaOnly: extra(left, right), aresOnly: extra(right, left) };
}

test("plate type and nozzle offer the selected printer's options and reach the slice", async ({ page }) => {
  const orca = oraclePath(
    "ORCA_APPDIR",
    "the project-edit oracle",
    "an extraction of the official OrcaSlicer 2.5.0-beta AppImage, see scripts/orca-parity.sh",
  );
  const probe = presetSelectProbe();
  if (orca && !probe)
    throw new Error(
      "ARES_ORCA_PRESET_SELECT_BIN is unset while ORCA_APPDIR is set: the comparison needs the plater export",
    );
  test.setTimeout(400_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));

  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await install(page, "Bambu Lab");

  // A1 mini: two plates are not supported; the nozzle combo lists the model's printer variants.
  await chooseModel(page, "Bambu Lab A1 mini");
  const a1mini = (await combo(page, "Printer preset").getAttribute("title"))!;
  const plate = plateOracle("BBL", a1mini);
  const plateCombo = page.getByRole("button", { name: "Plate type", exact: true });
  await expect(plateCombo).toHaveText(plate.selected);
  await plateCombo.press("ArrowDown");
  const menu = page.getByRole("menu");
  await expect(menu.getByRole("menuitemradio")).toHaveText(plate.labels);
  await expect(menu.getByRole("menuitemradio", { checked: true })).toHaveText(plate.selected);
  await page.keyboard.press("Escape");
  await expect(plateCombo).toBeFocused();
  const { machines, field } = vendorPrinters("BBL");
  const variants = [
    ...new Set(
      [...machines.keys()]
        .filter((name) => field(name, "printer_model") === "Bambu Lab A1 mini")
        .map((name) => field(name, "printer_variant")!),
    ),
  ].sort();
  const nozzleCombo = page.getByRole("button", { name: "Nozzle diameter", exact: true });
  await expect(nozzleCombo).toHaveText(`${field(a1mini, "printer_variant")} mm`);
  await expect(await openPrinterOptions(nozzleCombo)).toHaveText(variants.map((variant) => `${variant} mm`));
  await page.keyboard.press("Escape");
  await page.screenshot({ path: `${artifacts}a1-mini.png` });

  // Another diameter selects the model's printer with that variant (get_similar_printer_preset).
  await choosePrinterOption(nozzleCombo, "0.6 mm");
  await expect(combo(page, "Printer preset")).toHaveAttribute("title", "Bambu Lab A1 mini 0.6 nozzle");
  await expect(nozzleCombo).toHaveText("0.6 mm");
  // The chosen plate is stored for the printer and comes back after a reload.
  await choosePrinterOption(plateCombo, BED_TYPE);
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await expect(combo(page, "Printer preset")).toHaveAttribute("title", "Bambu Lab A1 mini 0.6 nozzle", {
    timeout: 60_000,
  });
  await expect(plateCombo).toHaveText("Textured PEI Plate");
  await page.screenshot({ path: `${artifacts}a1-mini-0.6.png` });

  // A printer without a BBL vendor or support_multi_bed_types has no plate combo (Plater.cpp:641-646).
  await install(page, "LH");
  await chooseModel(page, "LH Stinger");
  await expect(plateCombo).toHaveCount(0);
  await expect(nozzleCombo).toBeVisible();

  // Project mode: the X1C project's plate type is editable and slices as the edited project.
  await page.getByTestId("import-input").setInputFiles(PROJECT);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  const project = JSON.parse(strFromU8(unzipSync(readFileSync(PROJECT))["Metadata/project_settings.config"])) as Record<
    string,
    string
  >;
  await combo(page, "Printer preset").click();
  await page
    .getByRole("listbox", { name: "Printer preset" })
    .getByRole("group", { name: "Project presets" })
    .getByRole("option", { name: project.printer_settings_id, exact: true })
    .click();
  await expect(plateCombo).toHaveText(BED_TYPES.find(([value]) => value === project.curr_bed_type)![1]);
  await choosePrinterOption(plateCombo, BED_TYPE);
  const web = await sliceAndExport(page, "web.gcode");
  expect(web).toContain(`; curr_bed_type = ${BED_TYPE}`);
  await page.screenshot({ path: `${artifacts}project.png` });
  // The plate edit slices as the project file holding that plate type.
  const edited = editedProject({ curr_bed_type: BED_TYPE });
  await page.getByTestId("import-input").setInputFiles(edited);
  await page
    .getByRole("dialog", { name: "Load 3MF" })
    .getByRole("button", { name: "Open as project", exact: true })
    .click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  expect(normalize(web, "Ares"), "the plate edit equals the edited project").toBe(
    normalize(await sliceAndExport(page, "edited.gcode"), "Ares"),
  );
  // Official OrcaSlicer on the plater export after the plate edit (BBL and LH installed): the header and bed
  // temperatures agree. Other lines are recorded: ares-core does not yet emit the bed-temperature branch of the X1C
  // filament_start_gcode (`M106 P3 S150` at a 55 °C bed) on either path.
  let orcaDiff: ReturnType<typeof lineDiff> | null = null;
  if (orca) {
    const selection = nativeSelection(probe!, `${artifacts}selection/`, PROJECT, ["BBL", "LH"]);
    const native = orcaGcode(
      platerExport(selection, PROJECT, `${artifacts}plater-export.3mf`, { curr_bed_type: BED_TYPE }),
    );
    const pick = (gcode: string) => gcode.split("\n").filter((line) => /^; curr_bed_type = |^M1[49]0 /.test(line));
    expect(pick(normalize(web, "Ares"))).toEqual(pick(native));
    orcaDiff = lineDiff(native, normalize(web, "Ares"));
  }
  writeFileSync(
    `${artifacts}result.json`,
    `${JSON.stringify({ a1mini, plate, variants, bedType: BED_TYPE, orcaDiff }, null, 2)}\n`,
  );
  expect(errors).toEqual([]);
});

test("opening a project applies its printer edits without renaming the installed preset", async ({ page }) => {
  test.setTimeout(400_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));

  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await install(page, "Bambu Lab");

  // PresetBundle.cpp:6320–6343: process, filament, printer; the printer's
  // different-settings entry protects its edit when refreshing the installed preset.
  const withNotes = (notes: string, filename: string) =>
    editedProject({ printer_notes: notes, different_settings_to_system: ["", "", "printer_notes"] }, filename);
  const project = JSON.parse(strFromU8(unzipSync(readFileSync(PROJECT))["Metadata/project_settings.config"])) as {
    printer_settings_id: string;
  };
  const loaded = withNotes("loaded profile", "loaded.3mf");
  await page.getByTestId("import-input").setInputFiles(loaded);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  expect(await sliceAndExport(page, "loaded-profile.gcode")).toContain("printer_notes = loaded profile");

  const notes = "embedded project profile";
  const reopened = withNotes(notes, "reopened.3mf");
  await page.getByTestId("import-input").setInputFiles(reopened);
  await page
    .getByRole("dialog", { name: "Load 3MF" })
    .getByRole("button", { name: "Open as project", exact: true })
    .click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.getByTestId("preset-error")).toHaveCount(0);

  // PresetCollection::load_external_preset (Preset.cpp:3133–3155) selects and edits
  // the installed preset under Always; the external-name branch is not taken.
  const probe = presetSelectProbe();
  if (probe) {
    const native = nativeSelection(probe, `${artifacts}reopened-selection/`, reopened, ["BBL"]);
    expect(native.printer.selected.name).toBe(project.printer_settings_id);
    expect(native.printer.edited.config.printer_notes.serialized).toBe(notes);
    expect(native.printer.dirty).toBe(true);
  }
  const printer = combo(page, "Printer preset");
  await expect(printer).toHaveAttribute("title", project.printer_settings_id);
  await printer.click();
  await expect(
    page.getByRole("option", { name: `${project.printer_settings_id}(reopened.3mf)`, exact: true }),
  ).toHaveCount(0);
  await page.keyboard.press("Escape");

  const gcode = await sliceAndExport(page, "differing-profile.gcode");
  expect(gcode).toContain(`printer_notes = ${notes}`);
  expect(errors).toEqual([]);
});

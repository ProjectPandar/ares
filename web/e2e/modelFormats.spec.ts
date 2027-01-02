import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { downloadProjectFile } from "./projectDownload";
import { browserGcodeForHeadlessComparison } from "./browserHeadlessGcode";
import { test } from "./failureDiagnostics";
import { primeTowerStart } from "./platerExport";
import { nativeEnv, oraclePath, runParityNextest } from "./oracleEnv";
import { normalize } from "./orcaGcode";
import { discardProject } from "./projectDrop";
import { lhModels, nativeSelection, presetSelectProbe } from "./presetSelectOracle";
import { choose, exportGcode, withPlaterStlLines } from "./presetSliceHelpers";

const root = fileURLToPath(new URL("../../", import.meta.url));
const read = (path: string) => readFileSync(`${root}${path}`);

const CUBE_OBJ = read("tests/parity/export-stl-direct/cube.obj");
const CUBE_AMF = read("tests/parity/export-stl-direct/cube.amf");
const CUBE_DRC = read("tests/parity/drc/cube_sequential.drc");
const CUBE_OLTP = read("tests/parity/export-stl-direct/valid.oltp");
const INCH_OBJ = read("tests/parity/convert-unit-inputs/inch.obj");
const METER_OBJ = read("tests/parity/convert-unit-inputs/meter.obj");

const COLORED_OBJ = Buffer.from(
  [
    "v 0 0 0 1 0 0",
    "v 10 0 0 0 1 0",
    "v 0 10 0 0 0 1",
    "v 0 0 10 1 1 0",
    "f 1 3 2",
    "f 1 2 4",
    "f 1 4 3",
    "f 2 3 4",
    "",
  ].join("\n"),
);

const ENDINGS = [
  { ext: "obj", mime: "model/obj", bytes: CUBE_OBJ },
  { ext: "amf", mime: "model/amf", bytes: CUBE_AMF },
  { ext: "drc", mime: "model/drc", bytes: CUBE_DRC },
  { ext: "oltp", mime: "model/oltp", bytes: CUBE_OLTP },
] as const;

function cubeMesh(size: number, z = 0) {
  const vertices = [
    [0, 0, z],
    [size, 0, z],
    [size, size, z],
    [0, size, z],
    [0, 0, z + size],
    [size, 0, z + size],
    [size, size, z + size],
    [0, size, z + size],
  ];
  const triangles = [
    [0, 2, 1],
    [0, 3, 2],
    [4, 5, 6],
    [4, 6, 7],
    [0, 1, 5],
    [0, 5, 4],
    [1, 2, 6],
    [1, 6, 5],
    [2, 3, 7],
    [2, 7, 6],
    [3, 0, 4],
    [3, 4, 7],
  ];
  return { vertices, triangles };
}

function amfXml(
  unit: string,
  objects: { name: string; vertices: number[][]; triangles: number[][] }[],
  instances: { object: number; z: number }[] = [],
): Buffer {
  const object = (item: { name: string; vertices: number[][]; triangles: number[][] }, index: number) =>
    `<object id="${index}"><metadata type="name">${item.name}</metadata><mesh><vertices>${item.vertices
      .map(([x, y, z]) => `<vertex><coordinates><x>${x}</x><y>${y}</y><z>${z}</z></coordinates></vertex>`)
      .join("")}</vertices><volume>${item.triangles
      .map(([a, b, c]) => `<triangle><v1>${a}</v1><v2>${b}</v2><v3>${c}</v3></triangle>`)
      .join("")}</volume></mesh></object>`;
  const constellation = instances.length
    ? `<constellation id="1">${instances
        .map(
          ({ object: index, z }) =>
            `<instance objectid="${index}"><deltax>0</deltax><deltay>0</deltay><deltaz>${z}</deltaz><rx>0</rx><ry>0</ry><rz>0</rz><scalex>1</scalex><scaley>1</scaley><scalez>1</scalez></instance>`,
        )
        .join("")}</constellation>`
    : "";
  return Buffer.from(
    `<?xml version="1.0" encoding="UTF-8"?>\n<amf unit="${unit}">${objects
      .map(object)
      .join("")}${constellation}</amf>\n`,
  );
}

const MULTIPART_AMF = amfXml(
  "millimeter",
  [
    { name: "low", ...cubeMesh(10, 0) },
    { name: "high", ...cubeMesh(10, 0) },
  ],
  [
    { object: 0, z: 0 },
    { object: 1, z: 20 },
  ],
);

const ZERO_VOLUME_AMF = amfXml("millimeter", [
  { name: "good", ...cubeMesh(10, 0) },
  {
    name: "flat",
    vertices: [
      [0, 0, 0],
      [10, 0, 0],
      [0, 10, 0],
    ],
    triangles: [[0, 1, 2]],
  },
]);

const INCH_AMF = amfXml("inch", [{ name: "inch-cube", ...cubeMesh(20, 0) }]);

async function openPage(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
}

const dropOverlay = (page: Page) => page.getByTestId("drop-overlay");

async function dropFiles(page: Page, files: { name: string; bytes: Buffer }[]) {
  const payload = files.map(({ name, bytes }) => ({ name, data: bytes.toString("base64") }));
  const transfer = await page.evaluateHandle((entries) => {
    const data = new DataTransfer();
    for (const { name, data: base64 } of entries) {
      data.items.add(new File([Uint8Array.from(atob(base64), (character) => character.charCodeAt(0))], name));
    }
    return data;
  }, payload);
  const target = page.getByTestId("workspace");
  await target.dispatchEvent("dragenter", { dataTransfer: transfer });
  await target.dispatchEvent("dragover", { dataTransfer: transfer });
  await expect(dropOverlay(page)).toBeVisible();
  await target.dispatchEvent("drop", { dataTransfer: transfer });
  await expect(dropOverlay(page)).toHaveCount(0);
}

for (const { ext, mime, bytes } of ENDINGS) {
  test(`${ext}: opens from the file dialog`, async ({ page }) => {
    await openPage(page);
    const name = `model.${ext}`;
    await page.getByTestId("import-input").setInputFiles({ name, mimeType: mime, buffer: bytes });
    await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
    await expect(page.getByTestId("object-count")).toHaveText("1");
    await expect(page.getByTestId("object-list")).toContainText(name);
    await expect(page.getByRole("dialog")).toHaveCount(0);
  });

  test(`${ext}: opens by drag and drop`, async ({ page }) => {
    await openPage(page);
    const name = `dropped.${ext}`;
    await dropFiles(page, [{ name, bytes }]);
    await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
    await expect(page.getByTestId("object-count")).toHaveText("1");
    await expect(page.getByTestId("object-list")).toContainText(name);
  });

  test(`${ext}: two files at once use the multipart question`, async ({ page }) => {
    await openPage(page);
    await page.getByTestId("import-input").setInputFiles([
      { name: `first.${ext}`, mimeType: mime, buffer: bytes },
      { name: `second.${ext}`, mimeType: mime, buffer: bytes },
    ]);
    const dialog = page.getByRole("dialog", { name: "An object with multiple parts was detected", exact: true });
    await expect(dialog).toBeVisible({ timeout: 60_000 });
    await dialog.getByRole("button", { name: "Yes", exact: true }).click();
    await expect(dialog).toHaveCount(0);
    await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
    await expect(page.getByTestId("object-count")).toHaveText("1");
  });
}

for (const yes of [true, false]) {
  test(`Object too small: ${yes ? "Yes scales" : "No keeps"} the model`, async ({ page }) => {
    await openPage(page);
    await page.getByTestId("import-input").setInputFiles({ name: "inch.obj", mimeType: "model/obj", buffer: INCH_OBJ });
    const dialog = page.getByRole("dialog", { name: "Object too small", exact: true });
    await expect(dialog).toBeVisible({ timeout: 60_000 });
    await expect(dialog).toContainText("The object from file inch.obj is too small, and may be in meters or inches.");
    await expect(dialog).toContainText("Do you want to scale to millimeters?");
    await dialog.getByRole("button", { name: yes ? "Yes" : "No", exact: true }).click();
    await expect(dialog).toHaveCount(0);
    await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
    await expect(page.getByTestId("object-count")).toHaveText("1");
    await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "inch.obj" }).click();
    await expect(page.getByRole("textbox", { name: "Size X", exact: true })).toHaveValue(yes ? "25.40" : "1.00");
  });

  test(`Multi-part object detected: ${yes ? "Yes merges" : "No keeps"} the objects`, async ({ page }) => {
    await openPage(page);
    await page
      .getByTestId("import-input")
      .setInputFiles({ name: "multipart.amf", mimeType: "model/amf", buffer: MULTIPART_AMF });
    const dialog = page.getByRole("dialog", { name: "Multi-part object detected", exact: true });
    await expect(dialog).toBeVisible({ timeout: 60_000 });
    await expect(dialog).toContainText("This file contains several objects positioned at multiple heights.");
    await expect(dialog).toContainText(
      "Instead of considering them as multiple objects, should the file be loaded as a single object with multiple parts?",
    );
    await dialog.getByRole("button", { name: yes ? "Yes" : "No", exact: true }).click();
    await expect(dialog).toHaveCount(0);
    await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
    await expect(page.getByTestId("object-count")).toHaveText(yes ? "1" : "2");
  });
}

test("meters get the same Object too small question", async ({ page }) => {
  await openPage(page);
  await page.getByTestId("import-input").setInputFiles({ name: "meter.obj", mimeType: "model/obj", buffer: METER_OBJ });
  const dialog = page.getByRole("dialog", { name: "Object too small", exact: true });
  await expect(dialog).toBeVisible({ timeout: 60_000 });
  await expect(dialog).toContainText("meter.obj");
  await dialog.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "meter.obj" }).click();
  await expect(page.getByRole("textbox", { name: "Size X", exact: true })).toHaveValue("100.00");
});

test("objects without volume show the original notice", async ({ page }) => {
  await openPage(page);
  await page
    .getByTestId("import-input")
    .setInputFiles({ name: "zero.amf", mimeType: "model/amf", buffer: ZERO_VOLUME_AMF });
  const dialog = page.getByRole("dialog", { name: "The volume of the object is zero" });
  await expect(dialog).toBeVisible({ timeout: 60_000 });
  await expect(dialog).toContainText("Objects with zero volume removed");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("1");
  await expect(page.getByTestId("object-list")).toContainText("good");
});

test("AMF inch files convert without the small-object question", async ({ page }) => {
  await openPage(page);
  await page.getByTestId("import-input").setInputFiles({ name: "inch.amf", mimeType: "model/amf", buffer: INCH_AMF });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "inch-cube" }).click();
  await expect(page.getByRole("textbox", { name: "Size X", exact: true })).toHaveValue("508.00");
});

test("coloured OBJ loads without colours and says so", async ({ page }) => {
  await openPage(page);
  await page
    .getByTestId("import-input")
    .setInputFiles({ name: "colored.obj", mimeType: "model/obj", buffer: COLORED_OBJ });
  const dialog = page.getByRole("dialog", { name: "Import Model", exact: true });
  await expect(dialog).toBeVisible({ timeout: 60_000 });
  await dialog.getByRole("button", { name: "Skip Matching", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("1");
});

test("a named model file imports as geometry into an existing project and keeps its presets", async ({ page }) => {
  await openPage(page);
  await page.getByTestId("import-input").setInputFiles(`${root}tests/parity/arachne/default-prisms.3mf`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("3");
  await dropFiles(page, [{ name: "onto-project.obj", bytes: CUBE_OBJ }]);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("4");
  await expect(page.getByTestId("object-list")).toContainText("onto-project.obj");
  await expect(page.locator(".titlebar-title")).toHaveText("*default-prisms.3mf - Ares");
});

test("saved project and exported G-code names drop the new endings", async ({ page }, info) => {
  await openPage(page);
  await page
    .getByTestId("import-input")
    .setInputFiles({ name: "my.model.obj", mimeType: "model/obj", buffer: CUBE_OBJ });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const project = await downloadProjectFile(page, info.outputPath("my.model.3mf"));
  expect(project.suggestedFilename()).toBe("my.model.3mf");
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 180_000 });
  const [gcode] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("navigation").getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  expect(gcode.suggestedFilename()).toMatch(/^my\.model_0\.2mm_PLA_Generic Klipper Printer_(?:<1s|\d+[dhms])+\.gcode$/);
});

test("damaged, empty and unknown files report the original errors and leave the plate empty", async ({ page }) => {
  await openPage(page);
  const status = page.getByTestId("status");
  await page
    .getByTestId("import-input")
    .setInputFiles({ name: "damaged.amf", mimeType: "model/amf", buffer: Buffer.from("not amf") });
  await expect(status).toHaveText("Import failed: Loading of a model file failed.", { timeout: 60_000 });
  await expect(page.getByText("No objects", { exact: true })).toBeVisible();

  const empty = amfXml("millimeter", []);
  await page.getByTestId("import-input").setInputFiles({ name: "empty.amf", mimeType: "model/amf", buffer: empty });
  await expect(status).toHaveText("Import failed: The supplied file couldn't be read because it's empty.", {
    timeout: 60_000,
  });
  await expect(page.getByText("No objects", { exact: true })).toBeVisible();

  await page
    .getByTestId("import-input")
    .setInputFiles({ name: "notes.xyz", mimeType: "application/octet-stream", buffer: Buffer.from("notes") });
  await expect(status).toHaveText(
    "Import failed: Unknown file format: input file must have .stl, .obj, or .amf(.xml) extension.",
    { timeout: 60_000 },
  );
  await expect(page.getByText("No objects", { exact: true })).toBeVisible();
});

/** Known cross-package diffs: the bed-temperature formula and pressure-advance comment spacing. */
function withKnownCrossPackageDiffs(gcode: string) {
  return gcode
    .split("\n")
    .filter((line) => !line.startsWith("; bed_temperature_formula = "))
    .map((line) =>
      line
        .replace(/^; estimated first layer printing time .*$/, "; estimated first layer printing time = <TIME>")
        .replace(/^PRINT_START_LHS BED=\d+/m, "PRINT_START_LHS BED=<BED>")
        .replace(/SET_PRESSURE_ADVANCE ADVANCE=([^ ;\n]+)\s*;/g, "SET_PRESSURE_ADVANCE ADVANCE=$1 ;"),
    )
    .join("\n");
}

test("opening cube.obj and slicing matches the original's G-code of the same geometry", async ({ page }, info) => {
  const orca = oraclePath(
    "ORCA_APPDIR",
    "the --load-settings oracle",
    "an extraction of the official OrcaSlicer 2.5.0-beta AppImage, see scripts/orca-parity.sh",
  );
  if (!orca) test.skip();
  const seeded = process.env.ARES_PARITY_SEEDED_REFERENCE === "1";
  const launcher = seeded ? process.env.ARES_ORCA_SEEDED_BIN : `${root}scripts/orca-parity.sh`;
  if (!launcher) throw new Error("Explicit seeded mode requires ARES_ORCA_SEEDED_BIN");
  const probe = presetSelectProbe();
  if (!probe) throw new Error("ARES_ORCA_PRESET_SELECT_BIN is required for the plater session's selected-preset lines");
  test.setTimeout(600_000);
  const artifacts = `${info.outputPath("")}/`;
  mkdirSync(artifacts, { recursive: true });
  const nativeRoot = `${mkdtempSync(`${tmpdir()}/ares-web-obj-oracle-`)}/`;
  const replayCpu =
    process.env.ORCA_REPLAY_CPU ?? /^Cpus_allowed_list:\s*(\d+)/m.exec(readFileSync("/proc/self/status", "utf8"))?.[1];
  try {
    runParityNextest(root, "test(profile_entry_3mf_load_settings) | test(profile_entry_stl_center_placement)", {
      ...process.env,
      ...(replayCpu ? { ORCA_REPLAY_CPU: replayCpu } : {}),
      ARES_ORCA_BIN: launcher,
      ...(seeded ? {} : nativeEnv(orca!)),
      ARES_PARITY_ARTIFACT_ROOT: nativeRoot,
    });
  } catch (error) {
    // The probe tests write their native artifacts before comparing Ares bytes; the
    // comparison may fail on the unrelated bed-temperature/comment-spacing diffs.
    const written = readdirSync(nativeRoot).some((name) =>
      existsSync(`${nativeRoot}${name}/center-reference/plate_1.gcode`),
    );
    if (!written) throw error;
  }
  const runs = readdirSync(nativeRoot)
    .filter((name) => name.startsWith("orca-runner-"))
    .map((name) => `${nativeRoot}${name}/`);
  const work = runs.find((directory) => existsSync(`${directory}selection.json`))!;
  const centerWork = runs.find((directory) => existsSync(`${directory}center-reference`))!;
  const selection = JSON.parse(readFileSync(`${work}selection.json`, "utf8")) as {
    machine: string;
    process: string;
    filaments: string[];
  };
  const session = nativeSelection(probe, `${artifacts}native/plater-session/`, `${work}profile-entry.3mf`, [], {
    wizard: { LH: lhModels() },
    select: { printer: selection.machine, process: selection.process, filaments: selection.filaments },
  });
  const inputs = JSON.parse(readFileSync(`${work}native-profile-inputs.json`, "utf8")) as {
    datadir: string;
    settings: string[];
    filaments: string[];
  };
  const loadPresets = [
    "--datadir",
    inputs.datadir,
    "--load-settings",
    inputs.settings.join(";"),
    "--load-filaments",
    inputs.filaments.join(";"),
  ];
  const plater = JSON.parse(session.full_fff_config) as { curr_bed_type: string; extruder_nozzle_stats: string[] };
  const lhNew = primeTowerStart(`${root}tests/parity/prime-tower-start/lh-stinger-new.3mf`);
  const stlProject = [
    "--curr-bed-type",
    plater.curr_bed_type,
    "--extruder-nozzle-stats",
    plater.extruder_nozzle_stats.join(";"),
    "--flush-volumes-vector",
    selection.filaments.flatMap(() => ["140", "140"]).join(","),
    "--wipe-tower-x",
    lhNew.wipe_tower_x[0],
    "--wipe-tower-y",
    lhNew.wipe_tower_y[0],
  ];
  mkdirSync(`${centerWork}selected-system-reference`);
  execFileSync(
    launcher,
    [
      ...loadPresets,
      ...stlProject,
      "--arrange",
      "0",
      "--slice",
      "0",
      "--outputdir",
      `${centerWork}selected-system-reference`,
      `${centerWork}cube10.stl`,
    ],
    {
      cwd: centerWork,
      stdio: ["ignore", "pipe", "pipe"],
      env: { ...process.env, ...(replayCpu ? { ORCA_REPLAY_CPU: replayCpu } : {}) },
    },
  );
  const nativeCenter = withPlaterStlLines(
    normalize(readFileSync(`${centerWork}selected-system-reference/plate_1.gcode`, "utf8"), "OrcaSlicer"),
    session,
  );

  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(`${message.text()} (${message.location().url})`);
  });
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(`${root}tests/parity/arachne/default-prisms.3mf`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All LH models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  const machine = JSON.parse(readFileSync(`${centerWork}center-machine.json`, "utf8")) as { printer_model: string };
  await choose(page, "Printer preset", "System presets", machine.printer_model);
  await choose(page, "Process preset", "System presets", selection.process);
  for (const [slot, filament] of selection.filaments.entries()) {
    await choose(page, `Filament ${slot + 1} preset`, "System presets", filament);
  }
  await expect(page.getByTestId("preset-slice-blocker")).toHaveCount(0);
  // cube10.obj is added to the open project; New Project empties the plate and keeps the selected presets.
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page
    .getByRole("menu", { name: "File", exact: true })
    .getByRole("menuitem", { name: "New Project", exact: true })
    .click();
  await discardProject(page);
  await expect(page.getByTestId("status")).toHaveText("Import a 3MF project or STL model to begin");
  await page.getByTestId("import-input").setInputFiles({ name: "cube10.obj", mimeType: "model/obj", buffer: CUBE_OBJ });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.getByTestId("object-list").locator("[data-object-id]")).toHaveCount(1);
  await expect(page.getByTestId("object-list")).toContainText("cube10.obj");
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  const browser = readFileSync(await exportGcode(page, artifacts), "utf8");
  writeFileSync(`${artifacts}result.json`, `${JSON.stringify({ selection, bytes: browser.length }, null, 2)}\n`);
  const comparable = await browserGcodeForHeadlessComparison(
    page,
    normalize(browser, "Ares").replaceAll("cube10.obj", "cube10.stl"),
    nativeCenter,
  );
  writeFileSync(`${artifacts}browser.gcode`, comparable);
  writeFileSync(`${artifacts}native.gcode`, nativeCenter);
  expect(
    withKnownCrossPackageDiffs(comparable),
    "browser OBJ G-code equals native G-code of the bed-centered cube",
  ).toBe(withKnownCrossPackageDiffs(nativeCenter));
  expect(errors).toEqual([]);
});

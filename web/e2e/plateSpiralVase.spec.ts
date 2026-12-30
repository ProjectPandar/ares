// Plate spiral-vase settings (PartPlate.cpp:423-440,575-596,4904-4938,7273-7305,7327-7364;
// ConfigManipulation.cpp:1449-1467; PlateSettingsDialog.cpp:455-459,629-640).
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { choose, PRESETS } from "./lhPresets";

const root = fileURLToPath(new URL("../../", import.meta.url));
const STEP = `${root}crates/ares-core/tests/fixtures/cad/step/cone_tilted_seam_pcurve.step`;
const artifacts = fileURLToPath(new URL("../../target/web-e2e/plate-spiral-vase/", import.meta.url));
const SINGLE = `${root}tests/parity/planar-cut/clone-single.3mf`;
const NOTICE =
  "Spiral mode only works when wall loops is 1, support is disabled, clumping detection by probing is disabled, top shell layers is 0, sparse infill density is 0 and timelapse type is traditional.";
const NOTICE_I3 = " But machines with I3 structure will not generate timelapse videos.";
const QUESTION =
  "Change these settings automatically?\nYes - Change these settings and enable spiral/vase mode automatically\nNo  - Cancel enabling spiral mode";
const INCOMPATIBLE = [
  ["wall_loops", "2"],
  ["top_shell_layers", "5"],
  ["sparse_infill_density", "15%"],
  ["enable_support", "1"],
  ["enforce_support_layers", "2"],
  ["ensure_vertical_shell_thickness", "ensure_all"],
  ["detect_thin_wall", "1"],
  ["timelapse_type", "1"],
  ["overhang_reverse", "1"],
] as const;

function project(
  plate: Record<string, string>,
  object: readonly (readonly [string, string])[],
  i3: boolean,
  secondPlate: Record<string, string> = {},
) {
  mkdirSync(artifacts, { recursive: true });
  const entries = unzipSync(readFileSync(SINGLE));
  const config = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  config.printer_structure = i3 ? "i3" : "corexy";
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(config));
  let xml = strFromU8(entries["Metadata/model_settings.config"]);
  const plateMeta = Object.entries(plate)
    .map(([key, value]) => `<metadata key="${key}" value="${value}"/>`)
    .join("");
  xml = xml.replace('<metadata key="plater_id" value="1"/>', `<metadata key="plater_id" value="1"/>${plateMeta}`);
  if (object.length) {
    const objectMeta = object.map(([key, value]) => `<metadata key="${key}" value="${value}"/>`).join("");
    const marker = '<metadata key="name" value="cut-prism.stl"/>';
    xml = xml.replace(marker, `${marker}${objectMeta}`);
  }
  if (Object.keys(secondPlate).length > 0) {
    const meta = Object.entries(secondPlate)
      .map(([key, value]) => `<metadata key="${key}" value="${value}"/>`)
      .join("");
    xml = xml.replace("  <assemble>", `  <plate><metadata key="plater_id" value="2"/>${meta}</plate>\n  <assemble>`);
  }
  entries["Metadata/model_settings.config"] = strToU8(xml);
  const path = `${artifacts}${i3 ? "i3" : "corexy"}-${Object.keys(plate).length}-${object.length}.3mf`;
  writeFileSync(path, zipSync(entries));
  return path;
}

async function open(page: Page, file: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(file);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

const settingsDialog = (page: Page) => page.getByRole("dialog", { name: "Plate Settings" });
const promptDialog = (page: Page) => page.getByRole("dialog", { name: "Spiral mode" });
const spiral = (page: Page) => settingsDialog(page).getByRole("combobox", { name: "Spiral vase" });
const openPlateSettings = async (page: Page, id = 1) => {
  await page.getByRole("button", { name: `Customize plate ${id}`, exact: true }).click();
  await expect(settingsDialog(page)).toBeVisible();
};
const okPlate = (page: Page) => settingsDialog(page).getByRole("button", { name: "OK", exact: true }).click();

/** The process page asks the same question for the global spiral mode (ConfigManipulation.cpp:470-508); Yes keeps it on. */
async function acceptGlobalSpiral(page: Page) {
  const question = page.getByTestId("config-rules-dialog");
  await expect(question).toContainText(NOTICE);
  await question.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(question).toHaveCount(0);
}

async function saveProject(page: Page, path: string) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("menuitem", { name: "Save Project", exact: true }).click(),
  ]);
  await download.saveAs(path);
  return strFromU8(unzipSync(readFileSync(path))["Metadata/model_settings.config"]);
}

test("plate spiral mode asks Yes/No, applies to objects, saves both states, and erases as global", async ({ page }) => {
  test.setTimeout(300_000);
  await open(page, project({}, INCOMPATIBLE, true));
  await openPlateSettings(page);
  await expect(spiral(page)).toHaveValue("Same as Global");
  await spiral(page).selectOption("Enable");
  await okPlate(page);
  const prompt = promptDialog(page);
  await expect(prompt).toBeVisible();
  await expect(prompt.locator("p")).toHaveText(`${NOTICE}${NOTICE_I3}\n\n${QUESTION}`);
  await prompt.getByRole("button", { name: "No", exact: true }).click();
  await expect(prompt).toHaveCount(0);
  await expect(settingsDialog(page)).toHaveCount(0);
  await openPlateSettings(page);
  await expect(spiral(page)).toHaveValue("Same as Global");
  await spiral(page).selectOption("Enable");
  await okPlate(page);
  await promptDialog(page).getByRole("button", { name: "Yes", exact: true }).click();
  await expect(settingsDialog(page)).toHaveCount(0);
  await openPlateSettings(page);
  await expect(spiral(page)).toHaveValue("Enable");
  await spiral(page).selectOption("Disable");
  await okPlate(page);
  await expect(promptDialog(page)).toHaveCount(0);
  await openPlateSettings(page);
  await expect(spiral(page)).toHaveValue("Disable");
  await spiral(page).selectOption("Same as Global");
  await okPlate(page);
  await expect(promptDialog(page)).toHaveCount(0);
  await openPlateSettings(page);
  await expect(spiral(page)).toHaveValue("Same as Global");
  await okPlate(page);
  const saved = await saveProject(page, `${artifacts}saved.3mf`);
  expect(saved).not.toContain('key="spiral_mode"');
});

test("effective global spiral mode returns early without a question", async ({ page }) => {
  test.setTimeout(300_000);
  const file = project({}, INCOMPATIBLE, false);
  const entries = unzipSync(readFileSync(file));
  const config = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  config.spiral_mode = "1";
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(config));
  const path = `${artifacts}global-spiral.3mf`;
  writeFileSync(path, zipSync(entries));
  await open(page, path);
  await acceptGlobalSpiral(page);
  await openPlateSettings(page);
  await expect(spiral(page)).toHaveValue("Same as Global");
  await spiral(page).selectOption("Enable");
  await okPlate(page);
  await expect(promptDialog(page)).toHaveCount(0);
  await expect(settingsDialog(page)).toHaveCount(0);
  await openPlateSettings(page);
  await expect(spiral(page)).toHaveValue("Same as Global");
  await okPlate(page);
  expect(await saveProject(page, `${artifacts}global-saved.3mf`)).not.toContain('key="spiral_mode"');
});

async function withGlobalSpiral(file: string, value: string) {
  const entries = unzipSync(readFileSync(file));
  const config = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  config.spiral_mode = value;
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(config));
  const path = `${artifacts}global-edit-${value}.3mf`;
  writeFileSync(path, zipSync(entries));
  return path;
}

async function setGlobalSpiral(page: Page, enabled: boolean) {
  await page.getByRole("tab", { name: "Others" }).click();
  const checkbox = page.getByRole("checkbox", { name: "spiral_mode", exact: true });
  await expect(checkbox).toBeVisible();
  if (enabled) {
    await checkbox.check();
    await acceptGlobalSpiral(page);
  } else await checkbox.uncheck();
}

test("the plate question uses the edited global spiral mode", async ({ page }) => {
  test.setTimeout(300_000);
  await open(page, project({}, INCOMPATIBLE, false));
  await setGlobalSpiral(page, true);
  await openPlateSettings(page);
  await expect(spiral(page)).toHaveValue("Same as Global");
  await spiral(page).selectOption("Enable");
  await okPlate(page);
  await expect(promptDialog(page)).toHaveCount(0);
  await expect(settingsDialog(page)).toHaveCount(0);
  await openPlateSettings(page);
  await expect(spiral(page)).toHaveValue("Same as Global");
  await settingsDialog(page).getByRole("button", { name: "Cancel", exact: true }).click();

  await open(page, await withGlobalSpiral(project({}, INCOMPATIBLE, false), "1"));
  await acceptGlobalSpiral(page);
  await setGlobalSpiral(page, false);
  await openPlateSettings(page);
  await expect(spiral(page)).toHaveValue("Same as Global");
  await spiral(page).selectOption("Enable");
  await okPlate(page);
  await expect(promptDialog(page)).toBeVisible();
  await promptDialog(page).getByRole("button", { name: "No", exact: true }).click();
  await expect(settingsDialog(page)).toHaveCount(0);
});

test("No keeps the filament sequences chosen with Enable", async ({ page }) => {
  test.setTimeout(300_000);
  for (const [plate, expectedSpiral] of [
    [{}, "Same as Global"],
    [{ spiral_mode: "false" }, "Disable"],
  ] as const) {
    await open(page, project(plate, INCOMPATIBLE, false));
    await openPlateSettings(page);
    await settingsDialog(page)
      .getByRole("combobox", { name: "First layer filament sequence" })
      .selectOption("Customize");
    await spiral(page).selectOption("Enable");
    await okPlate(page);
    await promptDialog(page).getByRole("button", { name: "No", exact: true }).click();
    await expect(settingsDialog(page)).toHaveCount(0);
    await openPlateSettings(page);
    await expect(settingsDialog(page).getByRole("combobox", { name: "First layer filament sequence" })).toHaveValue(
      "Customize",
    );
    await expect(spiral(page)).toHaveValue(expectedSpiral);
    await settingsDialog(page).getByRole("button", { name: "Cancel", exact: true }).click();
  }
});

async function selectPresets(page: Page) {
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog");
  await wizard.getByRole("button", { name: PRESETS.vendor, exact: true }).click();
  await wizard.getByRole("checkbox", { name: PRESETS.printer, exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm", exact: true }).click();
  await choose(page, "mouse", "Printer preset", "System presets", PRESETS.printer);
  await choose(page, "mouse", "Process preset", "System presets", PRESETS.process);
  await choose(page, "mouse", "Filament 1 preset", "System presets", PRESETS.filament);
}

test("a STEP session uses the edited global spiral mode", async ({ page }) => {
  test.setTimeout(300_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(STEP);
  const stepDialog = page.getByRole("dialog", { name: "STEP file import parameters", exact: true });
  await stepDialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(stepDialog).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await selectPresets(page);
  await setGlobalSpiral(page, true);
  await openPlateSettings(page);
  await expect(spiral(page)).toHaveValue("Same as Global");
  await spiral(page).selectOption("Enable");
  await okPlate(page);
  await expect(promptDialog(page)).toHaveCount(0);
  await expect(settingsDialog(page)).toHaveCount(0);
});

test("opening a saved spiral plate applies settings without a notice", async ({ page }) => {
  test.setTimeout(300_000);
  await open(page, project({ spiral_mode: "true" }, INCOMPATIBLE, false));
  await expect(promptDialog(page)).toHaveCount(0);
  const saved = await saveProject(page, `${artifacts}opened-saved.3mf`);
  expect(saved).toContain('<metadata key="wall_loops" value="1"/>');
  expect(saved).toContain('<metadata key="top_shell_layers" value="0"/>');
  expect(saved).toContain('<metadata key="timelapse_type" value="0"/>');
  expect(saved).toContain('<metadata key="spiral_mode" value="true"/>');
});

test("opening a saved spiral plate keeps the vase settings after undo", async ({ page }) => {
  test.setTimeout(300_000);
  await open(page, project({ spiral_mode: "true" }, INCOMPATIBLE, false));
  const opened = await saveProject(page, `${artifacts}opened-before-undo.3mf`);
  expect(opened).toContain('<metadata key="wall_loops" value="1"/>');
  expect(opened).toContain('<metadata key="top_shell_layers" value="0"/>');
  expect(opened).toContain('<metadata key="timelapse_type" value="0"/>');
  await page.keyboard.press("ControlOrMeta+z");
  await openPlateSettings(page);
  await expect(spiral(page)).toHaveValue("Enable");
  await settingsDialog(page).getByRole("button", { name: "Cancel", exact: true }).click();
  const after = await saveProject(page, `${artifacts}opened-after-undo.3mf`);
  expect(after).toContain('<metadata key="wall_loops" value="1"/>');
  expect(after).toContain('<metadata key="top_shell_layers" value="0"/>');
  expect(after).toContain('<metadata key="timelapse_type" value="0"/>');
  expect(after).toContain('<metadata key="spiral_mode" value="true"/>');
});

test("moving an object onto a spiral plate applies settings and shows one notice", async ({ page }) => {
  test.setTimeout(300_000);
  await open(page, project({}, INCOMPATIBLE, true, { spiral_mode: "true" }));
  await page.getByTestId("object-list").locator('[data-object-id="2"] .object-name').click();
  const positionX = page.getByRole("textbox", { name: "Position X", exact: true });
  await positionX.fill("374");
  await positionX.press("Enter");
  const notice = promptDialog(page);
  await expect(notice).toBeVisible();
  await expect(notice.locator("p")).toHaveText(`${NOTICE}${NOTICE_I3}`);
  await expect(notice.getByText("cut-prism.stl", { exact: true })).toBeVisible();
  await notice.getByRole("button", { name: "OK", exact: true }).click();
  await expect(notice).toHaveCount(0);
  const saved = await saveProject(page, `${artifacts}moved-saved.3mf`);
  expect(saved).toContain('<metadata key="wall_loops" value="1"/>');
  expect(saved).toContain('<metadata key="top_shell_layers" value="0"/>');
  expect(saved).toContain('<metadata key="overhang_reverse" value="0"/>');
  expect(saved).toContain('<metadata key="ensure_vertical_shell_thickness" value="ensure_all"/>');
  expect(saved).toContain('<metadata key="spiral_mode" value="true"/>');
});

test("undo takes plate and moved-object spiral settings back", async ({ page }) => {
  test.setTimeout(300_000);
  await open(page, project({}, INCOMPATIBLE, false));
  await openPlateSettings(page);
  await spiral(page).selectOption("Enable");
  await okPlate(page);
  await promptDialog(page).getByRole("button", { name: "Yes", exact: true }).click();
  await expect(settingsDialog(page)).toHaveCount(0);
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("menu", { name: "Edit" }).getByRole("menuitem", { name: "Undo", exact: true }).click();
  await openPlateSettings(page);
  await expect(spiral(page)).toHaveValue("Same as Global");
  await settingsDialog(page).getByRole("button", { name: "Cancel", exact: true }).click();
  const undone = await saveProject(page, `${artifacts}undo-plate.3mf`);
  expect(undone).not.toContain('key="spiral_mode"');
  expect(undone).toContain('<metadata key="wall_loops" value="2"/>');

  await open(page, project({}, INCOMPATIBLE, false, { spiral_mode: "true" }));
  await page.getByTestId("object-list").locator('[data-object-id="2"] .object-name').click();
  const positionX = page.getByRole("textbox", { name: "Position X", exact: true });
  await positionX.fill("374");
  await positionX.press("Enter");
  await promptDialog(page).getByRole("button", { name: "OK", exact: true }).click();
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("menu", { name: "Edit" }).getByRole("menuitem", { name: "Undo", exact: true }).click();
  await expect
    .poll(async () => (await saveProject(page, `${artifacts}undo-move.3mf`)).includes('key="wall_loops" value="2"'), {
      timeout: 10_000,
    })
    .toBe(true);
});

test("pasting an object onto a spiral plate applies settings without a notice", async ({ page }) => {
  test.setTimeout(300_000);
  await open(page, project({ spiral_mode: "true" }, INCOMPATIBLE, false));
  await page.getByTestId("object-list").locator('[data-object-id="2"] .object-name').click();
  for (const item of ["Copy", "Paste"]) {
    await page.getByRole("button", { name: "Edit", exact: true }).click();
    await page.getByRole("menu", { name: "Edit" }).getByRole("menuitem", { name: item, exact: true }).click();
  }
  await expect(promptDialog(page)).toHaveCount(0);
  await expect(page.getByTestId("object-count")).toHaveText("2");
  const saved = await saveProject(page, `${artifacts}pasted-saved.3mf`);
  expect(saved).toContain('<metadata key="wall_loops" value="1"/>');
  expect(saved).toContain('<metadata key="spiral_mode" value="true"/>');
});

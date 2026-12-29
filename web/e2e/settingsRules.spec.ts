// Process settings field rules and value-change dialogs (ConfigManipulation.cpp, v2.5.5).
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { coreConfigRules } from "./configRulesOracle";
import { test } from "./failureDiagnostics";

const root = fileURLToPath(new URL("../../", import.meta.url));
const SINGLE = `${root}tests/parity/planar-cut/clone-single.3mf`;
const RAMP = `${root}tests/parity/object-layer-profiles/ramp.3mf`;
const artifacts = `${root}target/web-e2e/settings-rules/`;

function patched(name: string, patch: Record<string, string | string[]>) {
  mkdirSync(artifacts, { recursive: true });
  const entries = unzipSync(readFileSync(SINGLE));
  const config = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  Object.assign(config, patch);
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(config));
  const path = `${artifacts}${name}.3mf`;
  writeFileSync(path, zipSync(entries));
  return path;
}

async function open(page: Page, file: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(file);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const slider = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await slider.boundingBox())!;
  await slider.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(slider).toHaveAttribute("aria-valuetext", "Expert settings");
}

const process = (page: Page) => page.getByTestId("process-settings");
const field = (page: Page, key: string) => process(page).locator(`[data-option="${key}"]`);
const tab = (page: Page, name: string) => process(page).getByRole("tab", { name, exact: true });
const rulesDialog = (page: Page) => page.getByTestId("config-rules-dialog");

async function commit(page: Page, key: string, value: string) {
  const input = field(page, key);
  await input.fill(value);
  await input.press("Enter");
}

async function saveProject(page: Page, path: string) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("menuitem", { name: "Save Project", exact: true }).click(),
  ]);
  await download.saveAs(path);
  return path;
}

const baseFacts = {
  printer: {
    gcode_flavor: "klipper",
    printer_structure: "corexy",
    min_layer_height: ["0.08", "0.08", "0.08", "0.08"],
    max_layer_height: ["0.32", "0.32", "0.32", "0.32"],
    extruder_max_nozzle_count: ["1"],
  },
  mode: "expert" as const,
  isBblPrinter: false,
  filaments: [{ filamentType: "PETG" }],
};

test("spiral vase asks Yes and No, and the core takes back the answer", async ({ page }) => {
  test.setTimeout(300_000);
  const patch = {
    wall_loops: "2",
    top_shell_layers: "5",
    sparse_infill_density: "15%",
    enable_support: "1",
    enforce_support_layers: "2",
    detect_thin_wall: "1",
    timelapse_type: "1",
    overhang_reverse: "1",
    spiral_mode: "0",
  };
  const expected = await coreConfigRules({
    call: "change",
    optKey: "spiral_mode",
    config: { ...patch, spiral_mode: true },
    facts: baseFacts,
  });
  const question = expected.messages[0];
  expect(question).toBeDefined();
  await open(page, patched("spiral-incompatible", patch));
  await tab(page, "Others").click();
  const spiral = field(page, "spiral_mode");
  await expect(spiral).not.toBeChecked();
  await spiral.check();
  const dialog = rulesDialog(page);
  await expect(dialog).toBeVisible();
  await expect(dialog.locator(".notice")).toHaveText(question.text);
  // Escape is the dialog's cancel answer: spiral mode is disabled again by the core.
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(spiral).not.toBeChecked();
  await spiral.check();
  await expect(dialog).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(dialog).toHaveCount(0);
  await expect(spiral).toBeChecked();
  await tab(page, "Strength").click();
  await expect(field(page, "wall_loops")).toHaveValue("1");
  await expect(field(page, "top_shell_layers")).toHaveValue("0");
  // Process edits take no plater snapshot: Ctrl+Z leaves the edited settings alone.
  await page.keyboard.press("ControlOrMeta+z");
  await expect(field(page, "wall_loops")).toHaveValue("1");
});

test("a field becomes disabled with the core reason and one disappears", async ({ page }) => {
  test.setTimeout(300_000);
  const start = { wall_generator: "classic", detect_thin_wall: "1", fuzzy_skin: "external" };
  const disabledExpected = await coreConfigRules({
    call: "fields",
    config: { ...start, wall_generator: "arachne" },
    facts: baseFacts,
  });
  const hiddenExpected = await coreConfigRules({
    call: "fields",
    config: { ...start, fuzzy_skin: "disabled_fuzzy" },
    facts: baseFacts,
  });
  await open(page, patched("field-states", start));
  await tab(page, "Strength").click();
  const thin = field(page, "detect_thin_wall");
  await expect(thin).toBeEnabled();
  await tab(page, "Quality").click();
  await field(page, "wall_generator").selectOption("arachne");
  await tab(page, "Strength").click();
  await expect(thin).toBeDisabled();
  await expect(thin).toHaveAttribute("title", disabledExpected.fields.detect_thin_wall.reason!);
  await tab(page, "Others").click();
  await expect(field(page, "fuzzy_skin_mode")).toBeVisible();
  await field(page, "fuzzy_skin").selectOption("disabled_fuzzy");
  await expect(field(page, "fuzzy_skin_mode")).toHaveCount(0);
  expect(hiddenExpected.fields.fuzzy_skin_mode.visible).toBe(false);
});

test("layer height below the printer minimum asks Adjust or Ignore", async ({ page }) => {
  test.setTimeout(300_000);
  const patch = { min_layer_height: ["0.2", "0.2", "0.2", "0.2"], layer_height: "0.2" };
  const facts = {
    ...baseFacts,
    printer: { ...baseFacts.printer, min_layer_height: ["0.2", "0.2", "0.2", "0.2"] },
  };
  const expected = await coreConfigRules({
    call: "change",
    optKey: "layer_height",
    config: { layer_height: 0.1 },
    facts,
  });
  const question = expected.messages[0];
  expect(question).toBeDefined();
  await open(page, patched("layer-minimum", patch));
  await tab(page, "Quality").click();
  const layer = field(page, "layer_height");
  await commit(page, "layer_height", "0.1");
  const dialog = rulesDialog(page);
  await expect(dialog).toBeVisible();
  await expect(dialog.locator(".notice")).toHaveText(question.text);
  await dialog.getByRole("button", { name: question.noLabel!, exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(layer).toHaveValue("0.1");
  await commit(page, "layer_height", "0.05");
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: question.yesLabel!, exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(layer).toHaveValue("0.2");
});

test("a silent correction reverts the field and reopening the saved project shows the same state", async ({
  page,
  context,
}) => {
  test.setTimeout(300_000);
  const patch = {
    wall_generator: "classic",
    detect_thin_wall: "1",
    detect_overhang_wall: "0",
    enable_support: "0",
  };
  await open(page, patched("silent-correction", patch));
  const overhang = field(page, "detect_overhang_wall");
  await expect(overhang).not.toBeChecked();
  await tab(page, "Support").click();
  await field(page, "enable_support").check();
  await expect(rulesDialog(page)).toHaveCount(0);
  await tab(page, "Quality").click();
  await expect(overhang).toBeChecked();
  await field(page, "wall_generator").selectOption("arachne");
  await tab(page, "Strength").click();
  const thin = field(page, "detect_thin_wall");
  await expect(thin).toBeDisabled();
  const reason = await thin.getAttribute("title");
  const saved = await saveProject(page, `${artifacts}saved-state.3mf`);
  const fresh = await context.newPage();
  await open(fresh, saved);
  await tab(fresh, "Strength").click();
  const reopened = field(fresh, "detect_thin_wall");
  await expect(reopened).toBeDisabled();
  await expect(reopened).toHaveAttribute("title", reason!);
  await tab(fresh, "Quality").click();
  await expect(field(fresh, "detect_overhang_wall")).toBeChecked();
  await fresh.close();
});

test("the mixed-sublayer warning stores its don't-show-again answer with the browser preferences", async ({ page }) => {
  test.setTimeout(300_000);
  const expected = await coreConfigRules({
    call: "change",
    optKey: "enable_mixed_color_sublayer",
    config: { enable_mixed_color_sublayer: true },
    facts: { ...baseFacts, hasVariableLayer: true, noWarnMixedSublayerVariableLayer: false },
  });
  const warning = expected.messages[0];
  expect(warning.dsa).toBe(true);
  await open(page, RAMP);
  await tab(page, "Quality").click();
  const sublayer = field(page, "enable_mixed_color_sublayer");
  await sublayer.check();
  const dialog = rulesDialog(page);
  await expect(dialog).toBeVisible();
  await expect(dialog.locator(".notice")).toHaveText(warning.text);
  await dialog.getByRole("checkbox", { name: "Don't show again", exact: true }).check();
  await dialog.getByRole("button", { name: warning.okLabel ?? "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(
    await page.evaluate(
      () =>
        (JSON.parse(localStorage.getItem("ares.config")!) as { noWarnMixedSublayerVariableLayer?: boolean })
          .noWarnMixedSublayerVariableLayer,
    ),
  ).toBe(true);
  await page.reload();
  await open(page, RAMP);
  await tab(page, "Quality").click();
  await field(page, "enable_mixed_color_sublayer").check();
  await expect(rulesDialog(page)).toHaveCount(0);
});

test("filament settings apply the core's update checks and field rules", async ({ page }) => {
  test.setTimeout(300_000);
  const expected = await coreConfigRules({
    call: "filament_update",
    config: { filament_max_volumetric_speed: "0.2", enable_pressure_advance: "0" },
    facts: { ...baseFacts, filamentPage: "filament", bedType: null },
  });
  const message = expected.messages[0];
  expect(message).toBeDefined();
  await open(
    page,
    patched("filament-rules", {
      filament_max_volumetric_speed: ["0.2"],
      enable_pressure_advance: ["0"],
    }),
  );
  await page.getByRole("button", { name: "Edit filament 1 settings" }).click();
  const filament = page.getByRole("dialog", { name: "Filament settings" });
  await expect(filament).toBeVisible();
  const dialog = rulesDialog(page);
  await expect(dialog).toBeVisible();
  await expect(dialog.locator(".notice")).toHaveText(message.text);
  await dialog.getByRole("button", { name: message.okLabel ?? "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  const pressure = filament.locator('[data-option="pressure_advance"]');
  await expect(pressure).toBeDisabled();
  await expect(pressure).toHaveAttribute("title", expected.fields.pressure_advance.reason!);
  await expect(filament.locator('[data-option="filament_max_volumetric_speed"]')).toHaveValue("0.5");
});

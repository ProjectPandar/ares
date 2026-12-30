// Process settings field rules and value-change dialogs (ConfigManipulation.cpp, v2.5.5).
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { downloadProjectFile } from "./projectDownload";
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
  await downloadProjectFile(page, path);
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
  expect(((await thin.getAttribute("title")) ?? "").split("\n\n")[0]).toBe(
    disabledExpected.fields.detect_thin_wall.reason,
  );
  await tab(page, "Others").click();
  await expect(field(page, "fuzzy_skin_mode")).toBeVisible();
  await field(page, "fuzzy_skin").selectOption("disabled_fuzzy");
  await expect(field(page, "fuzzy_skin_mode")).toHaveCount(0);
  expect(hiddenExpected.fields.fuzzy_skin_mode.visible).toBe(false);
});
test("a value set back to the project's keeps the rows that depend on it", async ({ page }) => {
  test.setTimeout(300_000);
  await open(page, patched("back-to-original", { enable_support: "1" }));
  await tab(page, "Support").click();
  const support = field(page, "enable_support");
  const threshold = field(page, "support_threshold_angle");
  await expect(threshold).toBeEnabled();
  await support.uncheck();
  await expect(threshold).toBeDisabled();
  await support.check();
  await expect(support).toBeChecked();
  await expect(threshold).toBeEnabled();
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
  // The rules finish in their worker after the dialog closes, then the page stores the answer.
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          (JSON.parse(localStorage.getItem("ares.config")!) as { noWarnMixedSublayerVariableLayer?: boolean })
            .noWarnMixedSublayerVariableLayer,
      ),
    )
    .toBe(true);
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
  expect(((await pressure.getAttribute("title")) ?? "").split("\n\n")[0]).toBe(expected.fields.pressure_advance.reason);
  await expect(filament.locator('[data-option="filament_max_volumetric_speed"]')).toHaveValue("0.5");
});
test("selected presets keep support filament 2 and ask with the real filament materials", async ({ page }) => {
  test.setTimeout(300_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(`${root}tests/parity/cube10.stl`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const slider = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await slider.boundingBox())!;
  await slider.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(slider).toHaveAttribute("aria-valuetext", "Expert settings");
  // A second filament selected from the installed presets: PLA (slot 1) + PETG (slot 2).
  await page.getByRole("button", { name: "Add one filament", exact: true }).click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  const filament2 = page.getByRole("button", { name: "Filament 2 preset", exact: true });
  await filament2.click();
  await page
    .getByRole("listbox", { name: "Filament 2 preset", exact: true })
    .getByRole("option", { name: "Generic PETG @System", exact: true })
    .click();
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expect(filament2).toHaveText("Generic PETG @System");

  await tab(page, "Support").click();
  await field(page, "enable_support").check();
  // Silent correction: detect_overhang_wall is turned on while support is enabled.
  await tab(page, "Quality").click();
  await expect(field(page, "detect_overhang_wall")).toBeChecked();
  // Disabled field: Arachne walls grey out detect_thin_wall.
  await field(page, "wall_generator").selectOption("arachne");
  await tab(page, "Strength").click();
  await expect(field(page, "detect_thin_wall")).toBeDisabled();

  await tab(page, "Support").click();
  const support = field(page, "support_filament");
  await support.click();
  await page.getByRole("menuitemradio", { name: /^Filament 2: PETG$/ }).click();
  const supportDialog = rulesDialog(page);
  await expect(supportDialog).toBeVisible();
  await expect(supportDialog.locator(".notice")).toContainText(
    "Non-soluble support materials are not recommended for support base.",
  );
  await supportDialog.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(supportDialog).toHaveCount(0);
  await expect(support).toHaveAttribute("data-filament-value", "2");
  // The support interface question uses the real selected filament materials (PETG interface, PLA base).
  const iface = field(page, "support_interface_filament");
  await iface.click();
  await page.getByRole("menuitemradio", { name: /^Filament 2: PETG$/ }).click();
  const dialog = rulesDialog(page);
  await expect(dialog).toBeVisible();
  await expect(dialog.locator(".notice")).toContainText("support material for the support interface");
  await dialog.getByRole("button", { name: "No", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(support).toHaveAttribute("data-filament-value", "2");
  await expect(iface).toHaveAttribute("data-filament-value", "2");
});

test("a failing rule call shows the error and keeps the last field state", async ({ page }) => {
  test.setTimeout(300_000);
  await page.addInitScript(() => {
    const post = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function (this: Worker, message: unknown, ...rest: unknown[]) {
      const record = message as { kind?: string; request?: string };
      if ((record?.kind === "configRules" || record?.kind === "evaluate") && typeof record.request === "string") {
        const request = JSON.parse(record.request) as {
          call?: string;
          optKey?: string;
          config?: Record<string, unknown>;
        };
        if (request.call === "change" && request.optKey === "layer_height" && request.config) {
          request.config.layer_height = "not-a-number";
          message = { ...record, request: JSON.stringify(request) };
        }
      }
      return post.apply(this, [message, ...rest] as Parameters<Worker["postMessage"]>);
    };
  });
  await open(page, patched("rule-error", { layer_height: "0.2" }));
  await tab(page, "Quality").click();
  const layer = field(page, "layer_height");
  await layer.fill("0.1");
  await layer.press("Enter");
  const alert = layer.locator("..").getByRole("alert");
  await expect(alert).toBeVisible();
  await expect(alert).toContainText("layer_height");
  await expect(layer).toHaveValue("0.2");
});

test("a scene change while a question is open keeps the answer", async ({ page }) => {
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
  await open(page, patched("scene-change-question", patch));
  await tab(page, "Others").click();
  await field(page, "spiral_mode").check();
  const dialog = rulesDialog(page);
  await expect(dialog).toBeVisible();
  await page
    .getByRole("button", { name: "Add plate", exact: true })
    .evaluate((element) => (element as HTMLButtonElement).click());
  await expect(dialog).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(dialog).toHaveCount(0);
  await expect(field(page, "spiral_mode")).toBeChecked();
  await tab(page, "Strength").click();
  await expect(field(page, "wall_loops")).toHaveValue("1");
  await expect(field(page, "top_shell_layers")).toHaveValue("0");
});

test("printer settings omit placeholder rows", async ({ page }) => {
  test.setTimeout(300_000);
  await open(page, SINGLE);
  await page.getByRole("button", { name: "Edit printer settings" }).click();
  const printer = page.getByRole("dialog", { name: "Printer settings" });
  await expect(printer.locator('[data-option="extruders_count"]')).toHaveCount(0);
  await printer
    .getByRole("tab", { name: /^Extruder \d+$/ })
    .first()
    .click();
  await expect(printer.getByText("Pre-slice warnings", { exact: true })).toHaveCount(0);
  await expect(printer.getByText("Modes", { exact: true })).toHaveCount(0);
});

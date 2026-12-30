import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { openProject } from "./mixedFilamentProject";

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/live-validation/", import.meta.url));
const CANTILEVER = `${root}tests/parity/ordered-slicing-warnings/cantilever-with-gap.3mf`;
const MULTI_BED = `${root}tests/parity/validation/print-bed-multi-used.3mf`;
const X1C = `${root}tests/parity/mixed-filament-runtime/physical-control.3mf`;

function patched(source: string, changes: Record<string, unknown>, name: string) {
  mkdirSync(artifacts, { recursive: true });
  const entries = unzipSync(readFileSync(source));
  const config = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  Object.assign(config, changes);
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(config));
  const path = `${artifacts}${name}`;
  writeFileSync(path, zipSync(entries));
  return path;
}

async function open(page: Page, project: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function expertMode(page: Page) {
  const switcher = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await switcher.boundingBox())!;
  await switcher.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(switcher).toHaveAttribute("aria-valuetext", "Expert settings");
}

const warnings = (page: Page) => page.getByTestId("slice-warning");
const errors = (page: Page) => warnings(page).filter({ has: page.locator("p", { hasText: /^Error:/ }) });

test("a validation error appears before Slice and clears after the setting is fixed", async ({ page }) => {
  test.setTimeout(300_000);
  const project = patched(CANTILEVER, { layer_height: "0.9" }, "layer-height-live.3mf");
  await open(page, project);
  const error = errors(page);
  const slicePlate = page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true });
  await expect(error).toHaveCount(1);
  await expect(error.locator("p")).toHaveText("Error:\nLayer height cannot exceed nozzle diameter.");
  await expect(error).toHaveAttribute("data-level", "error");
  await expect(slicePlate).toBeDisabled();
  await error.getByRole("button", { name: "Jump to [cantilever-with-gap] (layer_height)", exact: true }).click();
  const field = page.getByTestId("object-process-settings").locator('[data-option="layer_height"]');
  await expect(field).toBeFocused();
  await field.fill("0.2");
  await field.press("Enter");
  await expect(error).toHaveCount(0);
  await expect(slicePlate).toBeEnabled();
});

test("bed/filament mismatch shows the window text built from the validation parameters", async ({ page }) => {
  test.setTimeout(300_000);
  const project = patched(MULTI_BED, { hot_plate_temp: ["55", "0"] }, "bed-mismatch-window.3mf");
  await open(page, project);
  const error = errors(page);
  await expect(error).toHaveCount(1);
  await expect(error.locator("p")).toHaveText(
    "Error:\nPlate 1: High Temp Plate is not suggested for use printing filament 2 (Bambu PLA Basic). If you still want to do this print job, please set this filament's bed temperature to a number that is not zero.",
  );
});

test("a non-BBL bed warning uses the curr_bed_type option label", async ({ page }) => {
  test.setTimeout(300_000);
  const project = patched(
    CANTILEVER,
    { cool_plate_temp: ["0"], support_multi_bed_types: "1" },
    "bed-warning-label.3mf",
  );
  await open(page, project);
  const warning = warnings(page).filter({ hasText: "Smooth Cool Plate" });
  await expect(warning).toHaveCount(1);
  await expect(warning.locator("p")).toHaveText(
    "WARNING:\nPlate 1: filament 1 (Creality Generic PLA(bed-warning-label.3mf)) has a bed temperature of 0 on the Smooth Cool Plate. Filament presets use 0 for plates that do not suit the filament; if you did not set it on purpose, choose another plate.",
  );
  await expect(warning).toHaveAttribute("data-kind", "validation");
});

test("a Default Plate validation error keeps its raw message", async ({ page }) => {
  test.setTimeout(300_000);
  const project = patched(
    CANTILEVER,
    {
      curr_bed_type: "Default Plate",
      default_bed_type: "Textured PEI Plate",
      printer_model: "BL-P001",
      support_multi_bed_types: "1",
    },
    "default-plate-live.3mf",
  );
  await open(page, project);
  const error = errors(page);
  await expect(error).toHaveCount(1);
  await expect(error.locator("p")).toHaveText("Error:\ncurr_bed_type Default Plate has no first-layer temperature");
});

test("an empty plate shows no live validation notice", async ({ page }) => {
  test.setTimeout(300_000);
  const project = patched(CANTILEVER, { layer_height: "0.9" }, "layer-height-empty.3mf");
  await open(page, project);
  const error = errors(page);
  await expect(error).toHaveCount(1);
  await page.keyboard.press("ControlOrMeta+d");
  await expect(page.getByTestId("object-list").getByRole("treeitem", { name: /cantilever-with-gap/ })).toHaveCount(0);
  await expect(error).toHaveCount(0);
  await page.waitForTimeout(400);
  await expect(warnings(page)).toHaveCount(0);
});

test("Slice all stays available while Slice plate is disabled by a validation error", async ({ page }) => {
  test.setTimeout(300_000);
  const project = patched(
    `${root}tests/parity/custom-gcode-overview/two-plates.3mf`,
    { layer_height: "0.9" },
    "multi-plate-error.3mf",
  );
  await open(page, project);
  await expect(errors(page)).toHaveCount(1);
  const nav = page.getByRole("navigation");
  await expect(nav.getByRole("button", { name: "Slice plate", exact: true })).toBeDisabled();
  await nav.getByRole("button", { name: "Slicing options" }).click();
  await page.getByRole("menuitemradio", { name: "Slice all" }).click();
  await expect(nav.getByRole("button", { name: "Slice all", exact: true })).toBeEnabled();
});

test("a closed validation notice returns after the plate is repaired and broken again", async ({ page }) => {
  test.setTimeout(300_000);
  const project = patched(CANTILEVER, { layer_height: "0.9" }, "layer-height-repeat.3mf");
  await open(page, project);
  const error = errors(page);
  const jump = error.getByRole("button", {
    name: "Jump to [cantilever-with-gap] (layer_height)",
    exact: true,
  });
  await expect(error).toHaveCount(1);
  await jump.click();
  const field = page.getByTestId("object-process-settings").locator('[data-option="layer_height"]');
  await expect(field).toBeFocused();
  await error.getByRole("button", { name: "Close", exact: true }).click();
  await expect(error).toHaveCount(0);
  const slicePlate = page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true });
  await expect(slicePlate).toBeDisabled();
  await field.fill("0.2");
  await field.press("Enter");
  await expect(slicePlate).toBeEnabled();
  await field.fill("0.9");
  await field.press("Enter");
  await page.getByTestId("config-rules-dialog").getByRole("button", { name: "Ignore", exact: true }).click();
  await expect(error).toHaveCount(1);
});

test("a plate's error does not disable Slice plate on another plate", async ({ page }) => {
  test.setTimeout(300_000);
  await open(page, `${root}tests/parity/custom-gcode-overview/two-plates.3mf`);
  const tree = page.getByTestId("object-list");
  // Plate 1, its cube, Plate 2, its cube.
  await tree.getByRole("treeitem").nth(1).click();
  const positionX = page.getByRole("textbox", { name: "Position X", exact: true });
  await positionX.fill("220");
  await positionX.press("Enter");
  const error = errors(page).filter({ hasText: "Following objects are laid over the boundary" });
  await expect(error).toHaveCount(1);
  const slicePlate = page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true });
  await expect(slicePlate).toBeDisabled();
  await tree
    .getByRole("treeitem", { name: /^Plate 2\b/ })
    .locator(".object-name")
    .click();
  await expect(slicePlate).toBeEnabled({ timeout: 150 });
  await expect(error).toHaveCount(0, { timeout: 150 });
  await page.waitForTimeout(500);
  await expect(error).toHaveCount(0);
  await expect(slicePlate).toBeEnabled();
});

test("unsaved edits of a filament preset are checked", async ({ page }) => {
  test.setTimeout(300_000);
  await openProject(page, X1C);
  await expertMode(page);
  const error = errors(page);
  await page.getByRole("button", { name: "Filament 1 actions", exact: true }).click();
  await page.getByRole("menuitem", { name: "Edit", exact: true }).click();
  const filament = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await filament.getByRole("tab", { name: "Filament", exact: true }).click();
  const temperature = filament.getByRole("spinbutton", { name: "cool_plate_temp", exact: true });
  await temperature.fill("0");
  await temperature.blur();
  await expect(error.locator("p")).toHaveText(
    "Error:\nPlate 1: Cool Plate is not suggested for use printing filament 1 (Bambu PLA Basic). If you still want to do this print job, please set this filament's bed temperature to a number that is not zero.",
  );
  await temperature.fill("35");
  await temperature.blur();
  await expect(error).toHaveCount(0);
});

test("unsaved edits of a printer preset are checked", async ({ page }) => {
  test.setTimeout(300_000);
  await openProject(page, X1C);
  // The settings of an opened project's own printer are read-only: choose a printer first.
  const chosen = page.getByRole("button", { name: "Printer preset", exact: true });
  await chosen.click();
  await page.getByRole("option", { name: "Bambu Lab X1 Carbon", exact: true }).click();
  await expect(chosen).toHaveAttribute("title", "Bambu Lab X1 Carbon 0.4 nozzle", { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await expertMode(page);
  await page.getByRole("button", { name: "Edit printer settings", exact: true }).click();
  const printer = page.getByRole("dialog", { name: "Printer settings", exact: true });
  await printer.getByRole("tab", { name: "Extruder", exact: true }).click();
  const nozzle = printer.getByRole("textbox", { name: "nozzle_diameter", exact: true });
  await nozzle.fill("0.1");
  await nozzle.blur();
  await expect(errors(page).locator("p")).toHaveText("Error:\nLayer height cannot exceed nozzle diameter.");
});

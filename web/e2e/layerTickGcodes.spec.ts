import { mkdirSync, mkdtempSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { layerTickGcodesProject } from "./layerTicksProject";
import { expectLayerTicksOracle } from "./layerTicksOracle";

// Pause, Custom G-code and Template ticks on the Preview's layer slider: the menu adds them at
// the chosen layer, the exported G-code carries the block and equals the Ares core result for the
// same saved project, and edit/delete commit the same way (IMSlider.cpp:1494-1634, GCode.cpp:4174-4258).

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/layer-tick-gcodes/", import.meta.url));

const status = (page: Page) => page.getByTestId("status");
const action = (page: Page, name: string) => page.getByRole("navigation").getByRole("button", { name, exact: true });
const slider = (page: Page) => page.getByTestId("layer-slider");
const topThumb = (page: Page) => slider(page).getByRole("slider", { name: "Top layer", exact: true });
const menuItem = (page: Page, name: string) => page.getByRole("menuitem", { name, exact: true });
const markers = (page: Page) => slider(page).getByRole("img", { name: /^(Pause|Template|Custom) at layer \d+$/ });
const marker = (page: Page, label: "Pause" | "Template" | "Custom", layer: number) =>
  slider(page).getByRole("img", { name: `${label} at layer ${layer}`, exact: true });
const dialog = (page: Page, name: string) => page.getByRole("dialog", { name, exact: true });

function workDirectory(name: string) {
  mkdirSync(artifacts, { recursive: true });
  return `${mkdtempSync(`${artifacts}${name}-`)}/`;
}

async function openProject(page: Page, project: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Snapmaker models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function slicePlate(page: Page) {
  await action(page, "Slice plate").click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 300_000 });
  await expect(page.getByTestId("toolpaths-pending")).toHaveCount(0);
}

async function openPreview(page: Page) {
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page.getByTestId("toolpaths-pending")).toHaveCount(0);
}

/** Picks the top thumb ten layers below the top. */
async function pickLayer(page: Page) {
  await topThumb(page).focus();
  await topThumb(page).press("End");
  await topThumb(page).press("PageDown");
  const [, layer, z] = /^Layer (\d+), ([\d.]+) mm$/.exec((await topThumb(page).getAttribute("aria-valuetext"))!)!;
  return { layer: Number(layer), z: Number(z) };
}

async function jumpToLayer(page: Page, layer: number) {
  await topThumb(page).focus();
  await page.keyboard.press("Shift+G");
  const jump = dialog(page, "Jump to layer");
  await expect(jump).toBeVisible();
  await jump.getByRole("textbox").fill(String(layer));
  await jump.getByRole("button", { name: "OK", exact: true }).click();
  await expect(jump).toHaveCount(0);
  await expect(topThumb(page)).toHaveAttribute("aria-valuenow", String(layer));
}

async function openMenu(page: Page) {
  await topThumb(page).click({ button: "right" });
}

async function sliceAndExport(page: Page, work: string) {
  await slicePlate(page);
  const [download] = await Promise.all([page.waitForEvent("download"), action(page, "Export G-code file").click()]);
  expect(download.suggestedFilename()).toMatch(/_plate_1\.gcode$/);
  const capture = `${work}${download.suggestedFilename()}`;
  await download.saveAs(capture);
  return { capture, lines: readFileSync(capture, "utf8").split("\n") };
}

async function saveProject(page: Page, path: string) {
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await page.getByRole("button", { name: "File", exact: true }).click();
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("menuitem", { name: "Save Project", exact: true }).click(),
  ]);
  await download.saveAs(path);
  return path;
}

/** The model layer at print Z `z`: the lines after its layer marker and before the next layer marker. */
function layerLines(lines: string[], z: number) {
  const snapmaker = lines.findIndex((line) => line.startsWith(";Z:") && Math.abs(Number(line.slice(3)) - z) < 0.006);
  if (snapmaker > 0) {
    const end = lines.findIndex((line, index) => index > snapmaker && line.startsWith(";Z:"));
    return lines.slice(snapmaker + 1, end < 0 ? undefined : end);
  }
  const bambu = lines.findIndex(
    (line, index) =>
      line.startsWith("; Z_HEIGHT:") &&
      Math.abs(Number(line.slice(11)) - z) < 0.006 &&
      lines.slice(Math.max(0, index - 3), index).some((previous) => previous === "; CHANGE_LAYER"),
  );
  expect(bambu).toBeGreaterThan(0);
  const end = lines.findIndex((line, index) => index > bambu && line === "; CHANGE_LAYER");
  return lines.slice(bambu + 1, end < 0 ? undefined : end);
}

test("Pause adds its machine script at the layer, and delete removes it", async ({ page }) => {
  test.setTimeout(900_000);
  const work = workDirectory("pause");
  await openProject(page, layerTickGcodesProject(`${work}ticks.3mf`));
  await slicePlate(page);
  await openPreview(page);
  const { layer, z } = await pickLayer(page);
  await openMenu(page);
  await menuItem(page, "Add Pause").click();
  const first = await sliceAndExport(page, work);
  await expect(marker(page, "Pause", layer)).toBeVisible();
  await expect(marker(page, "Pause", layer)).toHaveAttribute("title", /^[^\n]+\nPause: "M117 PAUSE_TICK"$/);
  expect(layerLines(first.lines, z).some((line) => line.includes("M117 PAUSE_TICK"))).toBe(true);
  const saved = await saveProject(page, `${work}with-pause.3mf`);
  await expectLayerTicksOracle(page, first.capture, saved);

  await openPreview(page);
  await jumpToLayer(page, layer);
  await openMenu(page);
  await menuItem(page, "Delete Pause").click();
  const second = await sliceAndExport(page, work);
  await expect(markers(page)).toHaveCount(0);
  expect(layerLines(second.lines, z).some((line) => line.includes("M117 PAUSE_TICK"))).toBe(false);
  const removed = await saveProject(page, `${work}without-pause.3mf`);
  await expectLayerTicksOracle(page, second.capture, removed);
});

test("Custom G-code adds and edits its block, and delete removes it", async ({ page }) => {
  test.setTimeout(900_000);
  const work = workDirectory("custom");
  await openProject(page, layerTickGcodesProject(`${work}ticks.3mf`));
  await slicePlate(page);
  await openPreview(page);
  const { layer, z } = await pickLayer(page);
  await openMenu(page);
  await menuItem(page, "Add Custom G-code").click();
  const custom = dialog(page, "Custom G-code");
  await expect(custom).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(custom).toHaveCount(0);
  await expect(markers(page)).toHaveCount(0);

  await openMenu(page);
  await menuItem(page, "Add Custom G-code").click();
  await custom.getByRole("textbox").fill("M117 CUSTOM_ONE");
  await page.keyboard.press("Enter");
  await expect(custom).toHaveCount(0);
  const first = await sliceAndExport(page, work);
  await expect(marker(page, "Custom", layer)).toBeVisible();
  expect(layerLines(first.lines, z).some((line) => line.includes("M117 CUSTOM_ONE"))).toBe(true);
  const saved = await saveProject(page, `${work}custom-one.3mf`);
  await expectLayerTicksOracle(page, first.capture, saved);

  await openPreview(page);
  await jumpToLayer(page, layer);
  await openMenu(page);
  await menuItem(page, "Edit Custom G-code").click();
  await expect(custom.getByRole("textbox")).toHaveValue("M117 CUSTOM_ONE");
  await custom.getByRole("textbox").fill("M117 CUSTOM_TWO");
  await page.keyboard.press("Enter");
  await expect(custom).toHaveCount(0);
  const edited = await sliceAndExport(page, work);
  const editedLayer = layerLines(edited.lines, z);
  expect(editedLayer.some((line) => line.includes("M117 CUSTOM_TWO"))).toBe(true);
  expect(editedLayer.some((line) => line.includes("M117 CUSTOM_ONE"))).toBe(false);
  const savedEdit = await saveProject(page, `${work}custom-two.3mf`);
  await expectLayerTicksOracle(page, edited.capture, savedEdit);

  await openPreview(page);
  await jumpToLayer(page, layer);
  await openMenu(page);
  await menuItem(page, "Delete Custom G-code").click();
  const removed = await sliceAndExport(page, work);
  await expect(markers(page)).toHaveCount(0);
  expect(layerLines(removed.lines, z).some((line) => line.includes("M117 CUSTOM_TWO"))).toBe(false);
  const savedRemoved = await saveProject(page, `${work}custom-removed.3mf`);
  await expectLayerTicksOracle(page, removed.capture, savedRemoved);
});

test("Template adds its rendered script at the layer, and delete removes it", async ({ page }) => {
  test.setTimeout(900_000);
  const work = workDirectory("template");
  await openProject(page, layerTickGcodesProject(`${work}ticks.3mf`));
  await slicePlate(page);
  await openPreview(page);
  const { layer, z } = await pickLayer(page);
  await openMenu(page);
  await menuItem(page, "Add Custom Template").click();
  const first = await sliceAndExport(page, work);
  await expect(marker(page, "Template", layer)).toBeVisible();
  await expect(marker(page, "Template", layer)).toHaveAttribute(
    "title",
    /^[^\n]+\nCustom Template: "M117 TEMPLATE_TICK"$/,
  );
  expect(layerLines(first.lines, z).some((line) => line.includes("M117 TEMPLATE_TICK"))).toBe(true);
  const saved = await saveProject(page, `${work}with-template.3mf`);
  await expectLayerTicksOracle(page, first.capture, saved);

  await openPreview(page);
  await jumpToLayer(page, layer);
  await openMenu(page);
  await menuItem(page, "Delete Custom Template").click();
  const second = await sliceAndExport(page, work);
  await expect(markers(page)).toHaveCount(0);
  expect(layerLines(second.lines, z).some((line) => line.includes("M117 TEMPLATE_TICK"))).toBe(false);
  const removed = await saveProject(page, `${work}without-template.3mf`);
  await expectLayerTicksOracle(page, second.capture, removed);
});

test("an STL session with the X1C preset shows and slices its selected pause script", async ({ page }) => {
  test.setTimeout(900_000);
  const work = workDirectory("stl-x1c");
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}tests/parity/cube10.stl`);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  const printer = page.getByRole("button", { name: "Printer preset", exact: true });
  await printer.click();
  await page.getByRole("option", { name: "Bambu Lab X1 Carbon", exact: true }).click();
  await expect(printer).toHaveAttribute("title", "Bambu Lab X1 Carbon 0.4 nozzle", { timeout: 60_000 });
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0, { timeout: 60_000 });
  await slicePlate(page);
  await openPreview(page);
  const { layer, z } = await pickLayer(page);
  await openMenu(page);
  await menuItem(page, "Add Pause").click();
  const capture = await sliceAndExport(page, work);
  await expect(marker(page, "Pause", layer)).toHaveAttribute("title", /^[^\n]+\nPause: "M400 U1"$/);
  expect(layerLines(capture.lines, z).some((line) => line.includes("M400 U1"))).toBe(true);
  const saved = await saveProject(page, `${work}x1c-pause.3mf`);
  await expectLayerTicksOracle(page, capture.capture, saved);
});

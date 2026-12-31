import { mkdirSync, mkdtempSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { layerTicksProject, SOURCE } from "./layerTicksProject";
import { expectLayerTicksOracle } from "./layerTicksOracle";

// Filament change ticks on the Preview's layer slider (IMSlider.cpp:1494-1634, Plater.cpp:8195-8215), saved as
// bbs_3mf.cpp:9079-9132 writes Metadata/custom_gcode_per_layer.xml.

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/layer-ticks/", import.meta.url));
const TICKS = "Metadata/custom_gcode_per_layer.xml";
/** Filament 2's colour in the J1 project. */
const BLUE = "#307CC0";

const status = (page: Page) => page.getByTestId("status");
/** The notebook's SideButtons. */
const action = (page: Page, name: string) => page.getByRole("navigation").getByRole("button", { name, exact: true });
/** The Preview's plate toolbar. */
const thumb = (page: Page, id: number) =>
  page.getByRole("navigation", { name: "Plates" }).getByRole("button", { name: `Plate ${id}`, exact: true });
const slider = (page: Page) => page.getByTestId("layer-slider");
const topThumb = (page: Page) => slider(page).getByRole("slider", { name: "Top layer", exact: true });
const marker = (page: Page, layer: number) =>
  slider(page).getByRole("img", { name: `Color at layer ${layer}`, exact: true });
const markers = (page: Page) => slider(page).getByRole("img", { name: /^(Color|Pause|Template|Custom) at layer \d+$/ });
const menuItem = (page: Page, name: string) => page.getByRole("menuitem", { name, exact: true });

/** A fresh directory of its own under the spec's artifacts; nothing is deleted. */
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

async function sliceAll(page: Page) {
  await action(page, "Slicing options").click();
  await page.getByRole("menuitemradio", { name: "Slice all" }).click();
  await action(page, "Slice all").click();
  await expect(page.getByTestId("slice-plate")).toHaveText("2", { timeout: 300_000 });
  await expect(status(page)).toContainText("Slice complete", { timeout: 300_000 });
}

/** Shows plate `id` in the Preview once its toolpaths are loaded. */
async function previewPlate(page: Page, id: number) {
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await thumb(page, id).click();
  await expect(page.getByTestId("toolpaths-pending")).toHaveCount(0);
}

/** Slices plate 1 alone, exports its G-code, and returns the capture's path and lines. */
async function slicePlate1(page: Page, work: string) {
  await previewPlate(page, 1);
  await action(page, "Slicing options").click();
  await page.getByRole("menuitemradio", { name: "Slice plate" }).click();
  await action(page, "Slice plate").click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 300_000 });
  await expect(page.getByTestId("toolpaths-pending")).toHaveCount(0);
  const [download] = await Promise.all([page.waitForEvent("download"), action(page, "Export G-code file").click()]);
  expect(download.suggestedFilename()).toMatch(/_plate_1\.gcode$/);
  const capture = `${work}${download.suggestedFilename()}`;
  await download.saveAs(capture);
  return { capture, lines: readFileSync(capture, "utf8").split("\n") };
}

/** Which plates the Preview's plate toolbar marks "Not sliced". */
async function unsliced(page: Page) {
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  const marked: number[] = [];
  for (const id of [1, 2]) if ((await thumb(page, id).textContent())?.includes("Not sliced")) marked.push(id);
  return marked;
}

/**
 * Puts plate 1's top thumb ten layers below the top, and returns its layer number and Z. Plate 1
 * becomes current one worker request before its own result loads and the layer span is reset to
 * every layer, so until then the slider on screen is the plate left behind: the thumb is moved off
 * the top first, and the top layer it is put back at is this plate's slider arriving.
 */
async function pickLayer(page: Page) {
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await topThumb(page).focus();
  await topThumb(page).press("Home");
  await expect(topThumb(page)).toHaveAttribute("aria-valuenow", "1");
  await previewPlate(page, 1);
  await expect
    .poll(async () => {
      const [shown, top] = await Promise.all([
        topThumb(page).getAttribute("aria-valuenow"),
        topThumb(page).getAttribute("aria-valuemax"),
      ]);
      return shown === top;
    })
    .toBe(true);
  await topThumb(page).focus();
  await topThumb(page).press("End");
  await topThumb(page).press("PageDown");
  const [, layer, z] = /^Layer (\d+), ([\d.]+) mm$/.exec((await topThumb(page).getAttribute("aria-valuetext"))!)!;
  return { layer: Number(layer), z: Number(z) };
}

/** Change Filament → Filament 2 from the top thumb's menu. */
async function addFilament2(page: Page, layer: number) {
  await topThumb(page).click({ button: "right" });
  await menuItem(page, "Change Filament").click();
  await menuItem(page, "Filament 2").click();
  await expect(page.getByRole("menu")).toHaveCount(0);
  await expect(topThumb(page)).toHaveAttribute("aria-valuenow", String(layer));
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

const savedTicks = (project: string) => {
  const entry = unzipSync(readFileSync(project))[TICKS];
  return entry && strFromU8(entry);
};

/** The file bbs_3mf.cpp:9079-9132 writes for a project whose only entry is plate 1's. */
const ticksFile = (layers: string[]) =>
  [
    '<?xml version="1.0" encoding="utf-8"?>',
    "<custom_gcodes_per_layer>",
    "<plate>",
    '<plate_info id="1"/>',
    ...layers,
    '<mode value="MultiAsSingle"/>',
    "</plate>",
    "</custom_gcodes_per_layer>",
  ].join("\n");

/** The saved filament change's `top_z`: the slider's Z, a float widened to double, with 17 significant digits. */
function savedTopZ(xml: string, z: number) {
  const [, topZ] = /<layer top_z="([^"]+)"/.exec(xml)!;
  expect(Number(topZ).toFixed(2)).toBe(z.toFixed(2));
  expect(Math.fround(Number(topZ))).toBe(Number(topZ));
  expect(topZ).toBe(
    Number(topZ)
      .toPrecision(17)
      .replace(/\.?0+$/, ""),
  );
  return topZ;
}

/**
 * The `;Z:` line of the layer at `z`, and the first line that selects filament 2 (T1) after it. The
 * machine start G-code selects filament 2 of its own accord once the plate prints with it (the J1
 * flushes that nozzle), so the tick's own tool change is the first one past its layer.
 */
function filament2From(lines: string[], z: number) {
  const layer = lines.findIndex((line) => line.startsWith(";Z:") && Math.abs(Number(line.slice(3)) - z) < 0.006);
  return { layer, change: lines.findIndex((line, index) => index > layer && /^T1\b/.test(line)) };
}

/** Opens the two-plate J1 project, slices both plates, and adds Filament 2 on plate 1's picked layer. */
async function withFilamentChange(page: Page, work: string) {
  await openProject(page, layerTicksProject(`${work}ticks.3mf`));
  await sliceAll(page);
  const picked = await pickLayer(page);
  await expect(markers(page)).toHaveCount(0);
  await addFilament2(page, picked.layer);
  return picked;
}

test("Change Filament adds a filament change at the selected layer of the current plate", async ({ page }) => {
  test.setTimeout(900_000);
  const work = workDirectory("add");
  const { layer, z } = await withFilamentChange(page, work);

  // Plater.cpp:8205-8210: a ToolChange invalidates the current plate only.
  expect(await unsliced(page)).toEqual([1]);

  const { capture, lines } = await slicePlate1(page, work);
  await expect(marker(page, layer)).toBeVisible();
  await expect(markers(page)).toHaveCount(1);
  const { layer: at, change } = filament2From(lines, z);
  expect(at).toBeGreaterThan(0);
  expect(change).toBeGreaterThan(at);
  expect(lines.slice(change + 1).find((line) => line.startsWith(";Z:"))).toBeDefined();

  const saved = await saveProject(page, `${work}saved.3mf`);
  const xml = savedTicks(saved);
  const topZ = savedTopZ(xml, z);
  expect(xml).toBe(
    ticksFile([`<layer top_z="${topZ}" type="2" extruder="2" color="${BLUE}" extra="" gcode="tool_change"/>`]),
  );
  await expectLayerTicksOracle(page, capture, saved);
});

test("a saved filament change shows again, and Delete Filament Change removes it", async ({ page }) => {
  test.setTimeout(900_000);
  const work = workDirectory("delete");
  const { layer } = await withFilamentChange(page, work);
  const withTick = await saveProject(page, `${work}with-tick.3mf`);

  // Load (bbs_3mf.cpp:3414-3498) keeps the plate's tick; the slider shows it once the plate is sliced.
  await openProject(page, withTick);
  await slicePlate1(page, work);
  await expect(marker(page, layer)).toBeVisible();

  await topThumb(page).focus();
  await topThumb(page).press("End");
  await topThumb(page).press("PageDown");
  await expect(topThumb(page)).toHaveAttribute("aria-valuenow", String(layer));
  await topThumb(page).click({ button: "right" });
  await expect(menuItem(page, "Change Filament")).toHaveCount(1);
  await menuItem(page, "Delete Filament Change").click();
  expect(await unsliced(page)).toEqual([1, 2]);

  const { capture, lines } = await slicePlate1(page, work);
  await expect(markers(page)).toHaveCount(0);
  expect(lines.some((line) => /^T1\b/.test(line))).toBe(false);

  // The plate keeps its entry with no tick (GetTicksValues, IMSlider.cpp:255-270).
  const saved = await saveProject(page, `${work}saved.3mf`);
  expect(savedTicks(saved)).toBe(ticksFile([]));
  await expectLayerTicksOracle(page, capture, saved);
});

test("the delete icon removes the tick at the selected thumb", async ({ page }) => {
  test.setTimeout(900_000);
  const work = workDirectory("icon");
  const { layer } = await withFilamentChange(page, work);
  await slicePlate1(page, work);
  await expect(marker(page, layer)).toBeVisible();

  const remove = slider(page).getByRole("button", { name: "Delete tick", exact: true });
  await topThumb(page).focus();
  await topThumb(page).press("End");
  await expect(remove).toHaveCount(0);
  await topThumb(page).press("PageDown");
  await remove.click();
  expect(await unsliced(page)).toEqual([1]);
  const saved = await saveProject(page, `${work}saved.3mf`);
  expect(savedTicks(saved)).toBe(ticksFile([]));
});

test("Change Filament is disabled while the plate prints with both filaments", async ({ page }) => {
  test.setTimeout(600_000);
  // The source project: coral.stl with filament 1 and azure.stl with filament 2 on one plate.
  await openProject(page, SOURCE);
  await action(page, "Slice plate").click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 300_000 });
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page.getByTestId("toolpaths-pending")).toHaveCount(0);
  await topThumb(page).focus();
  await topThumb(page).click({ button: "right" });
  await expect(menuItem(page, "Change Filament")).toHaveAttribute("aria-disabled", "true");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menu")).toHaveCount(0);
  await expect(markers(page)).toHaveCount(0);
});

test("the add menu has Pause, Custom G-code and Jump to layer", async ({ page }) => {
  test.setTimeout(600_000);
  await openProject(page, SOURCE);
  await action(page, "Slice plate").click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 300_000 });
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page.getByTestId("toolpaths-pending")).toHaveCount(0);
  await topThumb(page).focus();
  await topThumb(page).click({ button: "right" });
  for (const name of ["Add Pause", "Add Custom G-code", "Jump to layer"]) {
    await expect(menuItem(page, name)).toBeVisible();
  }
  await menuItem(page, "Jump to layer").click();
  const jump = page.getByRole("dialog", { name: "Jump to layer", exact: true });
  await expect(jump).toBeVisible();
  await expect(jump).toContainText("Please enter the layer number. (1 -");
  await jump.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(jump).toHaveCount(0);
  await topThumb(page).click({ button: "right" });
  await menuItem(page, "Add Custom G-code").click();
  const custom = page.getByRole("dialog", { name: "Custom G-code", exact: true });
  await expect(custom).toContainText("Enter Custom G-code used on current layer:");
  await expect(custom.getByRole("button", { name: "OK", exact: true })).toBeDisabled();
  await custom.getByRole("textbox").fill("M400");
  await custom.getByRole("button", { name: "OK", exact: true }).click();
  await expect(custom).toHaveCount(0);
  await expect(page.getByRole("img", { name: /^Custom at layer \d+$/ })).toBeVisible();
  await page.keyboard.press("Shift+G");
  await expect(page.getByRole("dialog", { name: "Jump to layer", exact: true })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog", { name: "Jump to layer", exact: true })).toHaveCount(0);
  await page.keyboard.press("Shift+G");
  const reopen = page.getByRole("dialog", { name: "Jump to layer", exact: true });
  await reopen.getByRole("textbox").fill("1");
  await page.keyboard.press("Enter");
  await expect(reopen).toHaveCount(0);
});

test("ticks loaded from a project show at their layers with their labels", async ({ page }) => {
  test.setTimeout(600_000);
  // Ender-3, one filament, cube10 in layers of 0.2 mm; plate 1 holds one tick of each type, in no order.
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page
    .getByTestId("import-input")
    .setInputFiles(`${repositoryRoot}tests/parity/custom-gcode-overview/two-plates.3mf`);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
  await previewPlate(page, 1);
  await action(page, "Slicing options").click();
  await page.getByRole("menuitemradio", { name: "Slice plate" }).click();
  await action(page, "Slice plate").click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 300_000 });
  await expect(page.getByTestId("toolpaths-pending")).toHaveCount(0);
  // Each tick goes to the first layer at or above its Z less 0.0011 (get_tick_from_value, IMSlider.cpp:1795-1805).
  // A layer keeps the first tick that lands on it (SetTicksValues, :284-288); the ticks at 0.2 and 0.1995 fall on
  // the Template's layer 1, and the one at 1000 is above the top layer (GUI_Preview.cpp:460-475).
  await expect(markers(page)).toHaveCount(6);
  expect(await markers(page).evaluateAll((items) => items.map((item) => item.getAttribute("aria-label")))).toEqual([
    "Template at layer 1",
    "Color at layer 2",
    "Color at layer 5",
    "Pause at layer 6",
    "Pause at layer 8",
    "Custom at layer 50",
  ]);
  const track = slider(page).locator(".layer-slider-track");
  const box = (await track.boundingBox())!;
  const last = Number(await topThumb(page).getAttribute("aria-valuemax")) - 1;
  const yFor = (layer: number) => box.y + box.height - (box.height * layer) / last;
  const hover = slider(page).locator(".layer-slider-hover-tick");
  const tooltip = page.getByRole("tooltip");
  await page.mouse.move(box.x + box.width / 2, yFor(2));
  await expect(hover).toBeVisible();
  expect(await hover.getAttribute("title")).toMatch(/^\d+[dhms]/);
  await expect(tooltip).toBeVisible();
  await expect(tooltip).toHaveText(/^\d+[dhms]/);
  const template = slider(page).getByRole("img", { name: "Template at layer 1", exact: true });
  expect(await template.getAttribute("title")).toMatch(/^Custom Template: "/);
  await page.mouse.move(box.x + box.width / 2, yFor(6));
  await expect(hover).toBeVisible();
  const pausePrefix = await hover.getAttribute("title");
  expect(pausePrefix).toMatch(/^\d+[dhms]/);
  await expect(tooltip).toHaveText(pausePrefix!);
  const pause = slider(page).getByRole("img", { name: "Pause at layer 8", exact: true });
  const pauseTitle = (await pause.getAttribute("title"))!;
  expect(pauseTitle).toMatch(/^[^\n]+\nPause: "/);
  expect(pauseTitle.split("\n")[0]).toBe(pausePrefix);
  await page.mouse.move(box.x + box.width / 2, yFor(7));
  await expect(page.locator(".layer-slider-tick-hover")).toBeVisible();
  await expect(tooltip).toBeVisible();
  await expect(tooltip).toHaveText(pauseTitle);
  await expect(hover).toHaveCount(0);
  await page.mouse.move(box.x + box.width / 2, (yFor(0) + yFor(1)) / 2);
  // The last of two overlapping tick boxes wins (IMSlider.cpp:761-775): layer 2's ColorChange
  // tick has no tooltip, while layer 1's Template tick below it has one.
  await expect(page.locator(".layer-slider-tick-hover")).toBeVisible();
  await expect(tooltip).toHaveCount(0);
  const hoverBox = page.locator(".layer-slider-tick-hover .left");
  await expect(hoverBox).toHaveCSS("background-color", "rgb(65, 65, 71)");
  await page.locator('button[title="Light theme"]').evaluate((button) => (button as HTMLElement).click());
  await expect(hoverBox).toHaveCSS("background-color", "rgb(219, 253, 231)");
  await page.locator('button[title="Dark theme"]').evaluate((button) => (button as HTMLElement).click());
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await expect(hover).toBeVisible();
  expect(await hover.getAttribute("title")).toMatch(/^\d+[dhms]/);
  await expect(tooltip).toBeVisible();
});

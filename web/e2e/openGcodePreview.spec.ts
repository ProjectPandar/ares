// Opening a `.gcode` file for preview: default view and the Settings block
// (`Plater.cpp:18215-18390`; `GCodeViewer.cpp:5359-5416`).
import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const artifacts = fileURLToPath(new URL("../../target/web-e2e/open-gcode-preview/", import.meta.url));
const settings = (page: Page) => page.getByTestId("legend-settings");

async function ready(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
}

async function sliceAndExport(page: Page, path: string) {
  await page.getByTestId("import-input").setInputFiles("../tests/parity/custom-gcode-overview/two-plates.3mf");
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  await download.saveAs(path);
}

test("opening a G-code file previews it and shows Settings in Line Type only", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  const path = `${artifacts}plate_1.gcode`;
  await ready(page);
  await sliceAndExport(page, path);

  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page).toHaveURL(/#\/preview$/);
  await expect(page.getByTestId("view-type")).toBeVisible({ timeout: 60_000 });
  await expect(page.getByTestId("view-type")).toHaveValue("FeatureType");
  await expect(settings(page)).toBeVisible();
  await expect(settings(page)).toContainText("Settings");
  await expect(settings(page)).toContainText("Printer:");
  await expect(settings(page)).toContainText("Print settings:");
  await expect(settings(page)).toContainText("Filament:");

  await page.getByTestId("view-type").selectOption("Summary");
  await expect(settings(page)).toHaveCount(0);
  await page.getByTestId("view-type").selectOption("ColorPrint");
  await expect(settings(page)).toHaveCount(0);
  await page.getByTestId("view-type").selectOption("FeatureType");
  await expect(settings(page)).toBeVisible();
});

test("a sliced project has no Settings block", async ({ page }) => {
  test.setTimeout(300_000);
  await ready(page);
  await page.getByTestId("import-input").setInputFiles("../tests/parity/custom-gcode-overview/two-plates.3mf");
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page.getByTestId("toolpaths-pending")).toHaveCount(0);
  await expect(settings(page)).toHaveCount(0);
});

test("opened G-code keeps preview-only mode guards and asks before Prepare", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  const path = `${artifacts}plate_1.gcode`;
  await ready(page);
  await sliceAndExport(page, path);

  // A changed project asks its save question before the G-code replaces it; Cancel keeps everything.
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  const layerHeight = page.getByTestId("process-settings").getByRole("textbox", { name: "layer_height", exact: true });
  await layerHeight.fill("0.25");
  await layerHeight.press("Enter");
  await expect(page.locator(".titlebar-title")).toContainText("*");
  const objects = await page.getByTestId("object-list").getByRole("treeitem").count();

  await page.getByTestId("import-input").setInputFiles(path);
  const save = page.getByRole("alertdialog", { name: "Ares - Save" });
  await expect(save).toBeVisible();
  await save.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(page).toHaveURL(/#\/prepare$/);
  await expect(page.locator(".titlebar-title")).toContainText("*");
  await expect(page.getByTestId("object-list").getByRole("treeitem")).toHaveCount(objects);

  await page.getByTestId("import-input").setInputFiles(path);
  await expect(save).toBeVisible();
  await save.getByRole("button", { name: "No", exact: true }).click();
  await expect(page).toHaveURL(/#\/preview$/);
  await expect(page.locator(".titlebar-title")).toHaveText("plate_1 - Ares");
  await expect(page.getByTestId("sidebar")).toHaveCount(0);
  const moves = page.getByRole("slider", { name: "Moves", exact: true });
  const lastMove = await moves.getAttribute("max");
  await expect(page.locator("[data-testid=moves-slider] .moves-slider-label")).toHaveText(lastMove!);

  // Slice, output, save, undo and plate selection are off in preview-only mode.
  const nav = page.getByRole("navigation");
  await expect(nav.getByRole("button", { name: "Slice plate", exact: true })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Export G-code file", exact: true })).toBeDisabled();
  await page.getByRole("button", { name: "Output options", exact: true }).click();
  await page.getByRole("menuitemradio", { name: "Print plate", exact: true }).click();
  await expect(page.getByRole("button", { name: "Print plate", exact: true })).toBeDisabled();
  await expect(page.getByRole("navigation", { name: "Plates", exact: true })).toHaveCount(0);

  const file = page.getByRole("button", { name: "File", exact: true });
  await file.click();
  const fileMenu = page.getByRole("menu", { name: "File", exact: true });
  await expect(fileMenu.getByRole("menuitem", { name: "Save Project", exact: true })).toHaveAttribute(
    "aria-disabled",
    "true",
  );
  await expect(fileMenu.getByRole("menuitem", { name: "Save Project as…", exact: true })).toHaveAttribute(
    "aria-disabled",
    "true",
  );
  await fileMenu.getByRole("menuitem", { name: "Export", exact: true }).hover();
  const exportMenu = page.getByRole("menu", { name: "Export", exact: true });
  for (const name of ["Export G-code...", "Export plate sliced file...", "Export all plate sliced file..."])
    await expect(exportMenu.getByRole("menuitem", { name, exact: true })).toHaveAttribute("aria-disabled", "true");
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  const editMenu = page.getByRole("menu", { name: "Edit", exact: true });
  await expect(editMenu.getByRole("menuitem", { name: "Undo", exact: true })).toBeDisabled();
  await expect(editMenu.getByRole("menuitem", { name: "Redo", exact: true })).toBeDisabled();
  await page.keyboard.press("Escape");

  // Import and drop answer with the original's message.
  await page.getByTestId("import-input").setInputFiles("../tests/parity/cube10.stl");
  await expect(page.getByText("Unable to add models in preview mode", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "OK", exact: true }).click();
  await expect(page.getByText("Unable to add models in preview mode", { exact: true })).toHaveCount(0);
  await page.evaluate(() => {
    const transfer = new DataTransfer();
    transfer.items.add(new File(["solid x\nendsolid x\n"], "cube.stl", { type: "model/stl" }));
    document
      .querySelector('[data-testid="workspace"]')!
      .dispatchEvent(new DragEvent("drop", { dataTransfer: transfer, bubbles: true, cancelable: true }));
  });
  await expect(page.getByText("Unable to add models in preview mode", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "OK", exact: true }).click();
  await expect(page.getByText("Unable to add models in preview mode", { exact: true })).toHaveCount(0);

  // Opening the same file again does nothing: the chosen layer range stays.
  const top = page.getByRole("slider", { name: "Top layer", exact: true });
  await expect(top).toBeVisible();
  await top.focus();
  await top.press("Home");
  await expect(top).toHaveAttribute("aria-valuenow", "1");
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.locator(".titlebar-title")).toHaveText("plate_1 - Ares");
  await expect(top).toHaveAttribute("aria-valuenow", "1");

  // Prepare asks first; No stays, Yes creates a new project and leaves preview-only mode.
  const prepare = page.getByRole("link", { name: "Prepare", exact: true });
  const question = "plate_1.gcode will be closed before creating a new model. Do you want to continue?";
  await prepare.click();
  await expect(page.getByText(question, { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "No", exact: true }).click();
  await expect(page).toHaveURL(/#\/preview$/);
  await expect(page.locator(".titlebar-title")).toHaveText("plate_1 - Ares");
  await prepare.click();
  await expect(page.getByText(question, { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(page).toHaveURL(/#\/prepare$/);
  await expect(page.locator(".titlebar-title")).toHaveText("Ares");
  await expect(nav.getByRole("button", { name: "Slice plate", exact: true })).toBeDisabled();
});

test("an opened two-filament G-code shows the window's Filament legend rows", async ({ page }) => {
  test.setTimeout(180_000);
  await ready(page);
  await page.getByTestId("import-input").setInputFiles("../tests/parity/open-gcode-preview/x1c-two-filaments.gcode");
  await expect(page).toHaveURL(/#\/preview$/);
  await expect(page.getByTestId("view-type")).toHaveValue("ColorPrint");
  const swatches = page.getByTestId("filament-legend").locator(".legend-swatch");
  await expect(swatches.nth(0)).toHaveCSS("background-color", "rgb(207, 48, 32)");
  await expect(swatches.nth(1)).toHaveCSS("background-color", "rgb(48, 124, 192)");
  const legend = page.getByTestId("filament-legend");
  const rows = legend.locator("tbody tr");
  const cells = (row: number) => rows.nth(row).locator("td");
  await expect(cells(0)).toHaveText(["1", "0.35 m 1.05g", "0.27 m 0.81g", "0.61 m 1.86g"]);
  await expect(cells(1)).toHaveText(["2", "0.29 m 0.86g", "0.32 m 0.96g", "0.60 m 1.82g"]);
  await expect(cells(2)).toHaveText(["Total", "0.63 m 1.91g", "0.58 m 1.77g", "1.21 m 3.68g"]);
  await expect(page.getByTestId("filament-changes")).toHaveText("Filament change times: 11");
  await expect(page.getByTestId("tool-changes")).toHaveText("Tool changes: 0");
  await expect(page.getByTestId("filament-cost")).toHaveText("Cost: 0.06");

  await page.getByTestId("view-type").selectOption("FeatureType");
  const estimation = page.getByTestId("legend-estimation");
  await expect(estimation).toContainText("Total Filament:");
  await expect(estimation).toContainText("1.21 m");
  await expect(estimation).toContainText("3.68g");
  await expect(estimation).toContainText("Model Filament:");
  await expect(estimation).toContainText("0.63 m");
  await expect(estimation).toContainText("1.91g");
  await expect(estimation).toContainText(/Cost:\s*0\.06/);
  await expect(estimation).toContainText(/Prepare time:\s*7m15s/);
  await expect(estimation).toContainText(/Model printing time:\s*18m16s/);
  await expect(estimation).toContainText(/Total time:\s*25m32s/);
});

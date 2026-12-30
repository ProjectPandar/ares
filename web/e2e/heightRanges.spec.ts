// Height range modifier: object menu add, both bounds, split, gap fill, remove, undo/redo
// each, save, reopen and slice (GUI_ObjectList.cpp layers editing, GUI_ObjectLayers.cpp).
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { oraclePath, runParityNextest } from "./oracleEnv";
import { installPrinters } from "./saveProjectSupport";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/height-ranges/", import.meta.url));
const fixture = `${repositoryRoot}tests/parity/object-layer-ranges/baseline.3mf`;
const status = (page: Page) => page.getByTestId("status");
const tree = (page: Page) => page.getByTestId("object-list");
const panel = (page: Page) => page.getByTestId("object-layers-panel");
const row = (page: Page, min: number, max: number) =>
  page.locator(`[data-testid="object-layer-row"][data-range="${min}:${max}"]`);
const rangeRows = (page: Page) => page.getByTestId("layer-range-row");
const menu = (page: Page) => page.getByRole("menu", { name: "Object menu" });
const action = (page: Page, name: string) => page.getByRole("navigation").getByRole("button", { name, exact: true });

async function openProject(page: Page, path: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function undo(page: Page) {
  await page.keyboard.press("Control+z");
}

async function redo(page: Page) {
  await page.keyboard.press("Control+y");
}

async function editBound(page: Page, min: number, max: number, side: "min" | "max", text: string) {
  const input = row(page, min, max).getByTestId(side === "min" ? "range-min" : "range-max");
  await input.fill(text);
  await input.press("Enter");
}

async function clickAdd(page: Page, min: number, max: number) {
  await row(page, min, max).getByTestId("range-add").click();
}

/** A focused field keeps Ctrl+Z for the browser (isShortcut), so leave the field first. */
async function blurEdit(page: Page) {
  await panel(page).locator(".object-layer-title").first().click();
}

async function saveProject(page: Page, path: string) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("menuitem", { name: "Save Project", exact: true }).click(),
  ]);
  await download.saveAs(path);
}

async function slice(page: Page, path: string) {
  await action(page, "Slice plate").click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 300_000 });
  const [download] = await Promise.all([page.waitForEvent("download"), action(page, "Export G-code file").click()]);
  await download.saveAs(path);
}

test("height ranges add, edit, split, fill, remove, undo/redo, save, reopen and slice", async ({ page }) => {
  test.setTimeout(600_000);
  mkdirSync(artifacts, { recursive: true });
  await installPrinters(page, "All Creality models");
  await openProject(page, fixture);

  const object = tree(page).getByRole("treeitem").filter({ hasText: "boundary.stl" }).first();
  await object.getByText("boundary.stl", { exact: true }).click({ button: "right" });
  await menu(page).getByRole("menuitem", { name: "Height Range Modifier", exact: true }).click();
  await expect(tree(page).getByTestId("layers-root")).toBeVisible();
  await expect(rangeRows(page)).toHaveCount(1);
  await expect(rangeRows(page).first()).toHaveText("Range 0.00-2.00 (mm)");
  await expect(panel(page)).toBeVisible();

  // Add layers snapshot, undo and redo.
  await undo(page);
  await expect(tree(page).getByTestId("layers-root")).toHaveCount(0);
  await redo(page);
  await expect(rangeRows(page)).toHaveCount(1);

  // Both bounds: Min Z then Max Z, each one undo step.
  await editBound(page, 0, 2, "min", "0.5");
  await expect(rangeRows(page).first()).toHaveText("Range 0.50-2.00 (mm)");
  await blurEdit(page);
  await undo(page);
  await expect(rangeRows(page).first()).toHaveText("Range 0.00-2.00 (mm)");
  await redo(page);
  await expect(rangeRows(page).first()).toHaveText("Range 0.50-2.00 (mm)");

  await editBound(page, 0.5, 2, "max", "3.5");
  await expect(rangeRows(page).first()).toHaveText("Range 0.50-3.50 (mm)");
  await blurEdit(page);
  await undo(page);
  await expect(rangeRows(page).first()).toHaveText("Range 0.50-2.00 (mm)");
  await redo(page);
  await expect(rangeRows(page).first()).toHaveText("Range 0.50-3.50 (mm)");

  // Append after the last range, then split the next range at the shared bound.
  await clickAdd(page, 0.5, 3.5);
  await expect(rangeRows(page)).toHaveCount(2);
  await expect(rangeRows(page).nth(1)).toHaveText("Range 3.50-5.50 (mm)");
  await clickAdd(page, 0.5, 3.5);
  await expect(rangeRows(page)).toHaveCount(3);
  await expect(rangeRows(page).nth(1)).toHaveText("Range 3.50-4.50 (mm)");
  await expect(rangeRows(page).nth(2)).toHaveText("Range 4.50-5.50 (mm)");
  await undo(page);
  await expect(rangeRows(page)).toHaveCount(2);
  await redo(page);
  await expect(rangeRows(page)).toHaveCount(3);

  // Open a gap and fill it with +.
  await editBound(page, 0.5, 3.5, "max", "3.2");
  await expect(rangeRows(page).first()).toHaveText("Range 0.50-3.20 (mm)");
  await blurEdit(page);
  await undo(page);
  await expect(rangeRows(page).first()).toHaveText("Range 0.50-3.50 (mm)");
  await redo(page);
  await expect(rangeRows(page).first()).toHaveText("Range 0.50-3.20 (mm)");
  await clickAdd(page, 0.5, 3.2);
  await expect(rangeRows(page)).toHaveCount(4);
  await expect(rangeRows(page).nth(1)).toHaveText("Range 3.20-3.50 (mm)");
  await undo(page);
  await expect(rangeRows(page)).toHaveCount(3);
  await redo(page);
  await expect(rangeRows(page)).toHaveCount(4);

  // Delete the filled gap range, undo and redo.
  await rangeRows(page).nth(1).click();
  await expect(panel(page)).toBeVisible();
  await page.keyboard.press("Delete");
  await expect(rangeRows(page)).toHaveCount(3);
  await expect(rangeRows(page).first()).toHaveText("Range 0.50-3.20 (mm)");
  await undo(page);
  await expect(rangeRows(page)).toHaveCount(4);
  await redo(page);
  await expect(rangeRows(page)).toHaveCount(3);

  const saved = `${artifacts}ranges.3mf`;
  await saveProject(page, saved);
  const xml = strFromU8(unzipSync(readFileSync(saved))["Metadata/layer_config_ranges.xml"]);
  const ranges = [...xml.matchAll(/<range min_z="([^"]+)" max_z="([^"]+)"/g)].map((match) => [
    Number(match[1]),
    Number(match[2]),
  ]);
  expect(ranges).toEqual([
    [0.5, 3.2],
    [3.5, 4.5],
    [4.5, 5.5],
  ]);

  const reopened = await page.context().newPage();
  await openProject(reopened, saved);
  const capture = `${artifacts}browser.gcode`;
  await slice(reopened, capture);
  await reopened.close();

  if (oraclePath("ARES_ORCA_NATIVE_BIN", "the Native OrcaSlicer binary", "the parity oracle environment")) {
    const nativeRoot = mkdtempSync(`${tmpdir()}/ares-web-height-ranges-`);
    runParityNextest(
      repositoryRoot,
      "test(runner::web_height_range_modifier::browser_height_ranges_match_native_on_saved_project)",
      {
        ...process.env,
        ARES_BROWSER_GCODE: capture,
        ARES_BROWSER_PROJECT: saved,
        ARES_REQUIRE_ORCA: "1",
        ARES_PARITY_ARTIFACT_ROOT: nativeRoot,
      },
    );
  }
  writeFileSync(`${artifacts}result.json`, `${JSON.stringify({ fixture, ranges, saved, capture }, null, 2)}\n`);
});

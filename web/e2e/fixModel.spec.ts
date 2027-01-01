// Fix Model / Fix All / Fix All Plates and the object-info (Repair) notice
// (GUI_Factories.cpp:1066-1073,2050-2068,2248; GUI_ObjectList.cpp:614-679,6439-6589;
// NotificationManager.cpp:3436-3470; Plater.cpp:23756-23855).
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/fix-model/", import.meta.url));
const DAMAGED = "tests/parity/fix-model/damaged-open.3mf";
const TWO_PLATES = "tests/parity/fix-model/two-plates-open.3mf";
const PAINTED = "tests/parity/fix-model/damaged-painted.3mf";
const CLEAN = "tests/parity/fix-model-info/non-round.3mf";
const ctrl = "ControlOrMeta";

const rows = (page: Page) => page.getByTestId("object-list").getByRole("treeitem");

async function load(page: Page, fixture: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${fixture}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

test.beforeEach(() => {
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
});

test("damaged model warning, (Repair) notice, repair message and one undo row", async ({ page }) => {
  test.setTimeout(300_000);
  await load(page, DAMAGED);
  const warning = page.locator(".object-warning");
  await expect(warning).toHaveCount(1);
  const tooltip = await warning.getAttribute("title");
  expect(tooltip).toContain("Remaining errors:");
  expect(tooltip).toContain("Click the icon to repair model object");

  const info = page.getByTestId("object-info-notice");
  await expect(info).toHaveAttribute("data-warning", "true");
  await expect(info).toContainText("Object name:");
  await expect(info).toContainText('Use "Fix Model" to repair the mesh.');
  const repair = page.getByTestId("object-info-repair");
  await expect(repair).toHaveText(" (Repair)");
  await page.screenshot({ path: `${artifacts}damaged.png` });

  await repair.click();
  const notice = page.getByTestId("fix-model-notice");
  await expect(notice).toContainText("The following model object has been repaired:");
  await expect(notice).toHaveAttribute("data-level", "print-info-short");
  await expect(warning).toHaveCount(0);
  await page.screenshot({ path: `${artifacts}repaired.png` });

  // One undo row restores the damaged mesh and its warning; redo returns to the repaired mesh.
  await page.keyboard.press(`${ctrl}+z`);
  await expect(warning).toHaveCount(1);
  await page.keyboard.press(`${ctrl}+y`);
  await expect(warning).toHaveCount(0);
  await page.keyboard.press(`${ctrl}+z`);
  await expect(warning).toHaveCount(1);

  // Object menu Fix Model is enabled for a selection, also for an open mesh, and reports no repair.
  const objectRow = rows(page).filter({ has: page.locator(".object-warning") });
  await objectRow.click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await menu.getByRole("menuitem", { name: "Modify", exact: true }).click();
  const fix = page.getByRole("menu", { name: "Modify" }).getByRole("menuitem", { name: "Fix Model", exact: true });
  await expect(fix).toBeEnabled();
  await fix.click();
  await expect(page.getByTestId("fix-model-notice")).toContainText("The following model object has been repaired:");
  writeFileSync(
    `${artifacts}result.json`,
    `${JSON.stringify({ fixture: DAMAGED, edits: ["(Repair) link", "undo/redo", "object menu Fix Model"] }, null, 2)}\n`,
  );
});

test("plate menu Fix All / Fix All Plates and multi-selection Fix Model", async ({ page }) => {
  test.setTimeout(300_000);
  await load(page, TWO_PLATES);
  const tree = page.getByTestId("object-list");
  await expect(tree.getByRole("treeitem")).toHaveCount(4);
  const plates = tree.getByRole("treeitem").filter({ hasText: /^Plate \d/ });
  await expect(plates).toHaveCount(2);

  await plates.nth(1).click({ button: "right" });
  const plateMenu = page.getByRole("menu", { name: "Plate menu" });
  await plateMenu.getByRole("menuitem", { name: "Modify", exact: true }).click();
  const modify = page.getByRole("menu", { name: "Modify", exact: true });
  const fixAll = modify.getByRole("menuitem", { name: "Fix All", exact: true });
  const fixAllPlates = modify.getByRole("menuitem", { name: "Fix All Plates", exact: true });
  await expect(fixAll).toBeEnabled();
  await expect(fixAllPlates).toBeEnabled();
  await fixAllPlates.click();
  await expect(page.getByTestId("fix-model-notice")).toContainText(
    "The following model objects have been repaired:\n   - cube10.stl\n   - cube10.stl",
  );
  await page.screenshot({ path: `${artifacts}plate-fix-all.png` });

  // Two selected object rows offer the direct multi-selection Fix Model item.
  await page.keyboard.press(`${ctrl}+z`);
  const objects = tree.getByRole("treeitem").filter({ hasNotText: /^Plate \d/ });
  await expect(objects).toHaveCount(2);
  await objects.nth(0).click();
  await objects.nth(1).click({ modifiers: ["Control"] });
  await objects.nth(1).click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  const fix = menu.getByRole("menuitem", { name: "Fix Model", exact: true });
  await expect(fix).toBeEnabled();
  await fix.click();
  await expect(page.getByTestId("fix-model-notice")).toContainText(
    "The following model objects have been repaired:\n   - cube10.stl\n   - cube10.stl",
  );
  writeFileSync(
    `${artifacts}result.json`,
    `${JSON.stringify({ fixture: TWO_PLATES, edits: ["plate menu Fix All Plates", "multi-selection Fix Model"] }, null, 2)}\n`,
  );
});

test("keep_painting stored value controls whether Fix Model drops painting", async ({ page }) => {
  test.setTimeout(300_000);
  await load(page, PAINTED);
  const fix = async () => {
    const row = rows(page).filter({ hasText: "cube10.stl" }).first();
    await row.click({ button: "right" });
    const menu = page.getByRole("menu", { name: "Object menu" });
    await menu.getByRole("menuitem", { name: "Modify", exact: true }).click();
    await page.getByRole("menu", { name: "Modify" }).getByRole("menuitem", { name: "Fix Model", exact: true }).click();
  };
  await fix();
  const painting = page.getByTestId("painting-removed-notice");
  await expect(painting).toContainText("Custom supports and color painting were removed before repairing.");
  await expect(painting).toHaveAttribute("data-level", "print-info");
  const result = page.getByTestId("fix-model-notice");
  await expect(result).toContainText("The following model object has been repaired:");
  await expect(result).toHaveAttribute("data-level", "print-info-short");
  await painting.getByRole("button", { name: "Close", exact: true }).click();
  await expect(painting).toHaveCount(0);
  await expect(result).toBeVisible();
  await page.evaluate(() => {
    const record = JSON.parse(localStorage.getItem("ares.config") ?? "null") ?? {
      version: 1,
      theme: "dark",
      mode: "simple",
      gcodeWindow: true,
      installedPrinters: {},
      printer: null,
      printers: {},
      installedFilaments: [],
      nozzleVolumeTypes: {},
      preferredFilamentMapMode: "Auto For Flush",
    };
    record.preferences = { ...(record.preferences ?? {}), keepPainting: true };
    localStorage.setItem("ares.config", JSON.stringify(record));
  });
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${PAINTED}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await fix();
  await expect(page.getByTestId("fix-model-notice")).toContainText("The following model object has been repaired:");
  await expect(page.getByTestId("fix-model-notice")).toHaveAttribute("data-level", "print-info-short");
  await expect(page.getByTestId("painting-removed-notice")).toHaveCount(0);
});

test("Escape clears the load info line; selecting shows it again", async ({ page }) => {
  test.setTimeout(300_000);
  await load(page, DAMAGED);
  const info = page.getByTestId("object-info-notice");
  await expect(info).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(info).toHaveCount(0);
  await rows(page).filter({ hasText: "cube10.stl" }).first().click();
  await expect(info).toBeVisible();
  await expect(info).toContainText("Object name: cube10.stl");
});

test("Fix Model with no mesh change keeps the sliced plate state", async ({ page }) => {
  test.setTimeout(300_000);
  await load(page, CLEAN);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  const row = rows(page).filter({ hasText: "cube10.stl" }).first();
  await row.click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await menu.getByRole("menuitem", { name: "Modify", exact: true }).click();
  await page.getByRole("menu", { name: "Modify" }).getByRole("menuitem", { name: "Fix Model", exact: true }).click();
  await expect(page.getByTestId("fix-model-notice")).toContainText("1 model object needed no repair.");
  await expect(page.getByTestId("status")).toContainText("Slice complete");
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page).toHaveURL(/\/preview$/);
});

test("non-model part selection shows no object info line", async ({ page }) => {
  test.setTimeout(300_000);
  const fixture = "tests/parity/planar-cut/split-nonmodel-modifier.3mf";
  await load(page, fixture);
  await page.getByRole("button", { name: "Toggle parts" }).click();
  const modifier = page.locator('[role="treeitem"][title="ParameterModifier"]');
  await expect(modifier).toHaveCount(1);
  await modifier.click();
  await expect(page.getByTestId("object-info-notice")).toHaveCount(0);
  const part = page.locator('[role="treeitem"][title="ModelPart"]');
  await part.click();
  const info = page.getByTestId("object-info-notice");
  await expect(info).toBeVisible();
  await expect(info).toContainText("Part name: cut-prism.stl");
  writeFileSync(
    `${artifacts}result.json`,
    `${JSON.stringify({ fixture, edits: ["modifier no line", "model part line"] }, null, 2)}\n`,
  );
});

test("several selected instances of one object count objects not rows", async ({ page }) => {
  test.setTimeout(300_000);
  const fixture = "tests/parity/fix-model-info/three-instance.3mf";
  await load(page, fixture);
  await page.getByRole("button", { name: "Toggle parts" }).click();
  const instance = (index: number) =>
    page
      .getByTestId("object-list")
      .getByRole("treeitem")
      .filter({ hasText: `Instance ${index}` });
  await instance(1).click();
  const info = page.getByTestId("object-info-notice");
  await expect(info).toContainText("Object name: cut-prism.stl");
  await instance(2).click({ modifiers: ["Control"] });
  await expect(info.locator(".notification-body p")).toHaveText("Number of currently selected objects: 1");
  await instance(3).click({ modifiers: ["Control"] });
  await expect(info).toHaveCount(0);
  writeFileSync(
    `${artifacts}result.json`,
    `${JSON.stringify({ fixture, edits: ["two of three instances count 1", "all instances no line"] }, null, 2)}\n`,
  );
});

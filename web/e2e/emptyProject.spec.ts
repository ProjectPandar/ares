// An empty project is a project (`Plater::new_project`, `Plater.cpp:16064-16188`): one empty
// plate with its toolbar, plate overlays, plate list rows and menus before any object exists.
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { choose } from "./lhPresets";
import { shownTab } from "./shownTab";

const root = fileURLToPath(new URL("../../", import.meta.url));
const STL = `${root}tests/parity/cube10.stl`;
const PROJECT = `${root}tests/parity/custom-gcode-overview/two-plates.3mf`;
const X1C = "Bambu Lab X1 Carbon 0.4 nozzle";
const P1S = "Bambu Lab P1S 0.4 nozzle";
const X1C_PLA = "Bambu PLA Basic @BBL X1C";
const P1S_PLA = "Bambu PLA Basic @BBL P1S 0.4 nozzle";

test.use({ firstRunConfig: false });

async function ready(page: Page) {
  await page.addInitScript(
    (config) => {
      if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(config));
    },
    {
      ...FIRST_RUN_CONFIG,
      installedPrinters: { BBL: { "Bambu Lab X1 Carbon": ["0.4"], "Bambu Lab P1S": ["0.4"] } },
      installedFilaments: [X1C_PLA, P1S_PLA],
      printer: X1C,
      printers: {
        [X1C]: { filaments: [X1C_PLA], process: "0.20mm Standard @BBL X1C" },
        [P1S]: { filaments: [P1S_PLA], process: "0.20mm Standard @BBL X1C" },
      },
    },
  );
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
}

const plateTree = (page: Page) => page.getByTestId("object-list").getByRole("treeitem", { name: /^Plate / });

test("an empty project shows its toolbar, plate number, icons and plate row", async ({ page }) => {
  await ready(page);
  await expect(page.locator(".titlebar-title")).toHaveText("Untitled - Ares");
  await expect(page.getByTestId("status")).toHaveText("Import a 3MF project or STL model to begin");
  await expect(page.locator(".canvas-hint-title")).toHaveText("Drag a 3MF project or STL model here");
  await expect(plateTree(page)).toHaveCount(1);
  await expect(plateTree(page).first()).toContainText("Plate 1");

  const main = page.getByRole("toolbar", { name: "Main toolbar", exact: true });
  await expect(main.getByRole("button", { name: "Add", exact: true })).toBeEnabled();
  await expect(main.getByRole("button", { name: "Add plate", exact: true })).toBeEnabled();
  for (const name of [
    "Auto orient",
    "Arrange",
    "Add instance",
    "Remove instance",
    "Split to objects",
    "Split to parts",
    "Variable layer height",
  ])
    await expect(main.getByRole("button", { name, exact: true })).toBeDisabled();
  const gizmos = page.getByRole("toolbar", { name: "Gizmos", exact: true });
  for (const name of ["Move", "Rotate", "Scale", "Cut", "Measure", "Assemble"])
    await expect(gizmos.getByRole("button", { name, exact: true })).toBeDisabled();
  await expect(
    page
      .getByRole("toolbar", { name: "Assembly view", exact: true })
      .getByRole("button", { name: "Assembly View", exact: true }),
  ).toBeDisabled();
  const icons = JSON.parse((await shownTab(page).getByTestId("viewport").getAttribute("data-plate-icons"))!) as {
    plate: number;
    action: string;
  }[];
  expect(icons.filter(({ plate }) => plate === 0).map(({ action }) => action)).toEqual(
    expect.arrayContaining(["delete", "orient", "arrange", "lock", "settings", "rename", "moveFront"]),
  );
  const plates = JSON.parse((await shownTab(page).getByTestId("viewport").getAttribute("data-plates"))!) as {
    origins: unknown[];
    current: number;
  };
  expect(plates.origins).toHaveLength(1);
  expect(plates.current).toBe(0);
  const nav = page.getByRole("navigation");
  await expect(nav.getByRole("button", { name: "Slice plate", exact: true })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Export G-code file", exact: true })).toBeDisabled();
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page).toHaveURL(/#\/preview$/);
  await expect(nav.getByRole("button", { name: "Slice plate", exact: true })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Export G-code file", exact: true })).toBeDisabled();
});

test("Add plate, plate names, locks and a printer change stay in the empty project", async ({ page }) => {
  await ready(page);
  const main = page.getByRole("toolbar", { name: "Main toolbar", exact: true });
  await main.getByRole("button", { name: "Add plate", exact: true }).click();
  await expect(plateTree(page)).toHaveCount(2);
  await main.getByRole("button", { name: "Add plate", exact: true }).click();
  await expect(plateTree(page)).toHaveCount(3);
  await plateTree(page).nth(1).click({ button: "right" });
  await page
    .getByRole("menu", { name: "Plate menu", exact: true })
    .getByRole("menuitem", { name: "Edit Plate Name", exact: true })
    .click();
  const nameDialog = page.getByRole("dialog", { name: "Edit Plate Name", exact: true });
  await nameDialog.getByRole("textbox").fill("Second");
  await nameDialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(plateTree(page).nth(1)).toContainText("Plate 2 (Second)");
  await plateTree(page).nth(2).click({ button: "right" });
  await page
    .getByRole("menu", { name: "Plate menu", exact: true })
    .getByRole("menuitem", { name: "Lock", exact: true })
    .click();
  await expect(plateTree(page).nth(2).getByRole("button", { name: "Lock plate 3" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );

  await choose(page, "mouse", "Printer preset", "System presets", "Bambu Lab P1S");
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toHaveAttribute("title", P1S);
  await expect(plateTree(page)).toHaveCount(3);
  await expect(plateTree(page).nth(1)).toContainText("Plate 2 (Second)");
  await expect(plateTree(page).nth(2).getByRole("button", { name: "Lock plate 3" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
});

test("an imported STL adds to the empty project, undo/redo keep the plate, and the G-code is unchanged", async ({
  page,
}, info) => {
  await ready(page);
  await page.getByTestId("import-input").setInputFiles(STL);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-list")).toContainText("cube10.stl");
  await expect(page.locator(".titlebar-title")).toContainText("cube10");

  await page.keyboard.press("Control+z");
  await expect(page.getByTestId("object-list")).not.toContainText("cube10.stl");
  await expect(plateTree(page)).toHaveCount(1);
  await expect(page.getByRole("toolbar", { name: "Main toolbar", exact: true })).toBeVisible();
  await page.keyboard.press("Control+Shift+z");
  await expect(page.getByTestId("object-list")).toContainText("cube10.stl");

  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 180_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  expect(download.suggestedFilename()).toBe("cube10_PLA_11m21s.gcode");
  const path = info.outputPath(download.suggestedFilename());
  await download.saveAs(path);
  expect(createHash("sha256").update(readFileSync(path)).digest("hex")).toBe(
    "00a7a9fc4fd155500036a35d853220ba05a75c2de6dcad1ea34d8ef948e290f7",
  );
});

test("New Project gives the empty state and keeps the filament colour", async ({ page }) => {
  await ready(page);
  await page.getByTestId("import-input").setInputFiles(STL);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("filament-swatch-1").click();
  const picker = page.getByRole("dialog", { name: "Color Picker", exact: true });
  await picker.getByRole("textbox", { name: "Hex color", exact: true }).fill("00C1AE");
  await picker.getByRole("textbox", { name: "Hex color", exact: true }).press("Enter");
  await picker.getByRole("button", { name: "OK", exact: true }).click();
  await expect(page.getByTestId("filament-swatch-1")).toHaveCSS("background-color", "rgb(0, 193, 174)");

  await page.getByRole("button", { name: "File", exact: true }).click();
  await page
    .getByRole("menu", { name: "File", exact: true })
    .getByRole("menuitem", { name: "New Project", exact: true })
    .click();
  const save = page.getByRole("alertdialog", { name: "Ares - Save" });
  if (await save.isVisible()) await save.getByRole("button", { name: "No", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Import a 3MF project or STL model to begin");
  await expect(plateTree(page)).toHaveCount(1);
  await expect(page.getByRole("toolbar", { name: "Main toolbar", exact: true })).toBeVisible();
  await expect(page.getByTestId("filament-swatch-1")).toHaveCSS("background-color", "rgb(0, 193, 174)");
});

test("opening a 3MF into an untouched empty project asks no question", async ({ page }) => {
  await ready(page);
  await page.getByTestId("import-input").setInputFiles(PROJECT);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByRole("dialog", { name: "Drop project file", exact: true })).toHaveCount(0);
  await expect(page.getByTestId("object-list")).toContainText("Plate 1");
});

test("Add Primitive from the empty plate menu adds the first object", async ({ page }) => {
  await ready(page);
  await plateTree(page).first().click({ button: "right" });
  await page
    .getByRole("menu", { name: "Plate menu", exact: true })
    .getByRole("menuitem", { name: "Add Primitive", exact: true })
    .click();
  await page
    .getByRole("menu", { name: "Add Primitive", exact: true })
    .getByRole("menuitem", { name: "Cube", exact: true })
    .click();
  const dialog = page.getByRole("dialog", { name: "Cube", exact: true });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(page.getByTestId("object-count")).toHaveText("1");
  await expect(page.getByTestId("object-list")).toContainText("Cube");
});

test("the free-area menu adds a handy model to the empty project", async ({ page }) => {
  test.setTimeout(300_000);
  await ready(page);
  const box = (await shownTab(page).getByTestId("viewport").locator("canvas").boundingBox())!;
  await page.mouse.click(box.x + box.width * 0.2, box.y + box.height * 0.2, { button: "right" });
  const menu = page.getByRole("menu", { name: "Default menu", exact: true });
  await expect(menu.getByRole("menuitem", { name: "Add Primitive", exact: true })).toBeEnabled();
  await expect(menu.getByRole("menuitem", { name: "Add Models", exact: true })).toBeEnabled();
  await menu.getByRole("menuitem", { name: "Add Handy models", exact: true }).click();
  await page
    .getByRole("menu", { name: "Add Handy models", exact: true })
    .getByRole("menuitem", { name: "3DBenchy", exact: true })
    .click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 120_000 });
  await expect(page.getByTestId("object-list")).toContainText("3DBenchy.drc");
});

test("Add plate stops at 36 plates", async ({ page }) => {
  test.setTimeout(180_000);
  await ready(page);
  const main = page.getByRole("toolbar", { name: "Main toolbar", exact: true });
  const add = main.getByRole("button", { name: "Add plate", exact: true });
  for (let index = 1; index < 36; index += 1) {
    await add.click();
    await expect(plateTree(page)).toHaveCount(index + 1);
  }
  await expect(plateTree(page)).toHaveCount(36);
  await expect(add).toBeDisabled();
});

test("right-click on the plate opens the plate menu with its empty enabled states", async ({ page }) => {
  await ready(page);
  const box = (await shownTab(page).getByTestId("viewport").locator("canvas").boundingBox())!;
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2, { button: "right" });
  const menu = page.getByRole("menu", { name: "Plate menu", exact: true });
  await expect(menu).toBeVisible();
  for (const name of [
    "Select All",
    "Select All Plates",
    "Delete All",
    "Arrange",
    "Auto Rotate",
    "Order By",
    "Modify",
    "Delete Plate",
  ])
    await expect(menu.getByRole("menuitem", { name, exact: true })).toBeDisabled();
  for (const name of ["Edit Plate Name", "Lock", "Add Primitive", "Add Handy models", "Add Models"])
    await expect(menu.getByRole("menuitem", { name, exact: true })).toBeEnabled();
});

test("an empty project saves as a 3MF, reopens clean and keeps its plates", async ({ page }, info) => {
  test.setTimeout(300_000);
  await ready(page);
  const fileButton = page.getByRole("button", { name: "File", exact: true });
  const fileMenu = page.getByRole("menu", { name: "File", exact: true });
  await fileButton.click();
  await expect(fileMenu.getByRole("menuitem", { name: "Save Project", exact: true })).toHaveAttribute(
    "aria-disabled",
    "true",
  );
  await expect(fileMenu.getByRole("menuitem", { name: "Save Project as…", exact: true })).toBeEnabled();
  await fileMenu.getByRole("menuitem", { name: "Export", exact: true }).hover();
  const exportMenu = page.getByRole("menu", { name: "Export", exact: true });
  for (const name of [
    "Export all objects as one STL...",
    "Export all objects as STLs...",
    "Export all objects as one DRC…",
    "Export all objects as DRCs…",
    "Export Generic 3MF...",
    "Export plate sliced file...",
    "Export all plate sliced file...",
    "Export G-code...",
    "Export toolpaths as OBJ…",
  ])
    await expect(exportMenu.getByRole("menuitem", { name, exact: true })).toHaveAttribute("aria-disabled", "true");
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");

  const main = page.getByRole("toolbar", { name: "Main toolbar", exact: true });
  await main.getByRole("button", { name: "Add plate", exact: true }).click();
  await expect(plateTree(page)).toHaveCount(2);
  await expect(page.locator(".titlebar-title")).toHaveText("*Untitled - Ares");
  await fileButton.click();
  await expect(fileMenu.getByRole("menuitem", { name: "Save Project", exact: true })).not.toHaveAttribute(
    "aria-disabled",
    "true",
  );
  await fileMenu.getByRole("menuitem", { name: "Save Project as…", exact: true }).click();
  const saveAs = page.getByRole("dialog", { name: "Save file as" });
  await expect(saveAs).toBeVisible();
  await saveAs.getByRole("textbox", { name: "Project name" }).fill("Empty Project");
  const [first] = await Promise.all([
    page.waitForEvent("download"),
    saveAs.getByRole("button", { name: "Save", exact: true }).click(),
  ]);
  expect(first.suggestedFilename()).toBe("Empty Project.3mf");
  const saved = info.outputPath("Empty Project.3mf");
  await first.saveAs(saved);
  await expect(page.locator(".titlebar-title")).toHaveText("Empty Project - Ares");

  await main.getByRole("button", { name: "Add plate", exact: true }).click();
  await expect(plateTree(page)).toHaveCount(3);
  await expect(page.locator(".titlebar-title")).toHaveText("*Empty Project - Ares");
  await fileButton.click();
  const [second] = await Promise.all([
    page.waitForEvent("download"),
    fileMenu.getByRole("menuitem", { name: "Save Project", exact: true }).click(),
  ]);
  expect(second.suggestedFilename()).toBe("Empty Project.3mf");
  await expect(page.locator(".titlebar-title")).toHaveText("Empty Project - Ares");

  await page.getByTestId("import-input").setInputFiles(saved);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.locator(".titlebar-title")).toHaveText("Empty Project.3mf - Ares");
  await expect(plateTree(page)).toHaveCount(2);
  const plates = JSON.parse((await shownTab(page).getByTestId("viewport").getAttribute("data-plates"))!) as {
    origins: unknown[];
    current: number;
  };
  expect(plates.origins).toHaveLength(2);
  expect(plates.current).toBe(0);
});

test("the Edit menu duplicates the empty current plate and keeps object rows disabled", async ({ page }) => {
  await ready(page);
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  const edit = page.getByRole("menu", { name: "Edit", exact: true });
  for (const name of [
    "Undo",
    "Redo",
    "Cut",
    "Copy",
    "Paste",
    "Delete Selected",
    "Delete All",
    "Clone Selected",
    "Select All",
    "Deselect All",
  ])
    await expect(edit.getByRole("menuitem", { name, exact: true })).toBeDisabled();
  await expect(edit.getByRole("menuitem", { name: "Duplicate Current Plate", exact: true })).toBeEnabled();
  await edit.getByRole("menuitem", { name: "Duplicate Current Plate", exact: true }).click();
  await expect(plateTree(page)).toHaveCount(2);
  const plates = JSON.parse((await shownTab(page).getByTestId("viewport").getAttribute("data-plates"))!) as {
    origins: unknown[];
    current: number;
  };
  expect(plates.current).toBe(0);
});

test("the empty Preview shows the plate strip and disabled slice and export", async ({ page }) => {
  await ready(page);
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  const strip = page.getByRole("navigation", { name: "Plates" });
  await expect(strip).toBeVisible();
  const thumb = strip.getByRole("button", { name: "Plate 1", exact: true });
  await expect(thumb).toHaveAttribute("aria-current", "true");
  await expect(thumb).toContainText("Not sliced");
  const summary = page.getByTestId("slice-summary");
  await expect(summary).toContainText("Plate not sliced.");
  await expect(summary.getByRole("button", { name: "Slice plate", exact: true })).toBeDisabled();
  await expect(page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Export G-code file", exact: true })).toBeDisabled();
});

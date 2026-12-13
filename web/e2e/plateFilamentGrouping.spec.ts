// A plate's filament grouping dialog: PartPlate's filament-map icon (PartPlate.cpp:2648-2656) opens
// FilamentMapDialog for that plate (Plater::open_filament_map_setting_dialog, Plater.cpp:23269-23330).
import { mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { oraclePath, runParityNextest } from "./oracleEnv";
import { savedGuiConfigLines } from "./platerOracle";
import { plateGroupingProject } from "./plateGroupingProject";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/plate-filament-grouping/", import.meta.url));
/** Two plates on an Ender-3: a single-extruder printer. */
const SINGLE_EXTRUDER = `${repositoryRoot}tests/parity/custom-gcode-overview/two-plates.3mf`;

const status = (page: Page) => page.getByTestId("status");
const plateRow = (page: Page, id: number) => page.getByRole("treeitem", { name: new RegExp(`^Plate ${id}\\b`) });
/** Selects by the name label: a click at the row's centre lands on the arrange icon, not the row. */
const selectPlateRow = (page: Page, id: number) => plateRow(page, id).locator(".object-name").click();
const groupingIcon = (page: Page, id: number) =>
  page.getByRole("button", { name: `Filament grouping of plate ${id}`, exact: true });
const dialog = (page: Page) => page.getByRole("dialog", { name: "Filament grouping" });
const capsule = (page: Page, name: "Auto" | "Custom") => dialog(page).getByRole("button", { name, exact: true });
/** The notebook's SideButtons. */
const action = (page: Page, name: string) => page.getByRole("navigation").getByRole("button", { name, exact: true });
/** The Preview's plate toolbar. */
const thumb = (page: Page, id: number) =>
  page.getByRole("navigation", { name: "Plates" }).getByRole("button", { name: `Plate ${id}`, exact: true });

/** The filament numbers a nozzle list of the dialog holds, in order. */
const nozzle = (page: Page, name: "Left Nozzle" | "Right Nozzle") =>
  dialog(page)
    .getByRole("group", { name, exact: true })
    .getByRole("listitem")
    .evaluateAll((items) => items.map((item) => Number(/\d+/.exec(item.textContent!)![0])));

async function installBambu(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
}

async function importProject(page: Page, project: string) {
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function openGrouping(page: Page, id: number, opens: "Auto" | "Custom") {
  await groupingIcon(page, id).click();
  await expect(dialog(page)).toBeVisible();
  await expect(plateRow(page, id)).toHaveAttribute("aria-selected", "true");
  await expect(capsule(page, opens)).toHaveAttribute("aria-pressed", "true");
  await expect(capsule(page, opens === "Auto" ? "Custom" : "Auto")).toHaveAttribute("aria-pressed", "false");
}

const ok = (page: Page) => dialog(page).getByRole("button", { name: "OK", exact: true }).click();
const cancel = (page: Page) => dialog(page).getByRole("button", { name: "Cancel", exact: true }).click();

/** Puts filament 2 on the left nozzle from the Custom page and applies it. */
async function groupBothLeft(page: Page) {
  await capsule(page, "Custom").click();
  expect(await nozzle(page, "Left Nozzle")).toEqual([1]);
  expect(await nozzle(page, "Right Nozzle")).toEqual([2]);
  await dialog(page).getByRole("button", { name: "Move filament 2 to the left nozzle", exact: true }).click();
  expect(await nozzle(page, "Left Nozzle")).toEqual([1, 2]);
  expect(await nozzle(page, "Right Nozzle")).toEqual([]);
  await ok(page);
  await expect(dialog(page)).toHaveCount(0);
}

async function sliceAll(page: Page) {
  await action(page, "Slicing options").click();
  await page.getByRole("menuitemradio", { name: "Slice all" }).click();
  await action(page, "Slice all").click();
  await expect(page.getByTestId("slice-plate")).toHaveText("2", { timeout: 240_000 });
  await expect(status(page)).toContainText("Slice complete", { timeout: 240_000 });
}

/** Which plates the Preview's plate toolbar marks "Not sliced". */
async function unsliced(page: Page) {
  await page.getByRole("link", { name: "Preview" }).click();
  const marked: number[] = [];
  for (const id of [1, 2]) if ((await thumb(page, id).textContent())?.includes("Not sliced")) marked.push(id);
  await page.getByRole("link", { name: "Prepare" }).click();
  return marked;
}

/** The `filament_map_mode` and `filament_maps` entries of each saved plate. */
function savedPlateGrouping(project: string) {
  const settings = strFromU8(unzipSync(readFileSync(project))["Metadata/model_settings.config"]);
  return (settings.match(/<plate>[\s\S]*?<\/plate>/g) ?? []).map((plate) =>
    Object.fromEntries(
      [...plate.matchAll(/<metadata key="(filament_map_mode|filament_maps)" value="([^"]*)"\/>/g)].map(
        ([, key, value]) => [key, value],
      ),
    ),
  );
}

const fresh = (name: string) => {
  const directory = `${artifacts}${name}/`;
  rmSync(directory, { recursive: true, force: true });
  mkdirSync(directory, { recursive: true });
  return directory;
};

test("the filament grouping icon is on a dual-extruder Bambu printer's plates only", async ({ page }) => {
  test.setTimeout(240_000);
  const work = fresh("icon");
  await installBambu(page);
  await importProject(page, plateGroupingProject(`${work}grouping.3mf`));
  for (const id of [1, 2]) {
    await expect(groupingIcon(page, id)).toBeVisible();
    await expect(groupingIcon(page, id)).toHaveAttribute("title", "Filament grouping");
  }
  // On an occupied plate the import asks first; opening it as a project switches to its printer.
  await page.getByTestId("import-input").setInputFiles(SINGLE_EXTRUDER);
  await page
    .getByRole("dialog", { name: "Load 3MF" })
    .getByRole("button", { name: "Open as project", exact: true })
    .click();
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toContainText(
    "Creality Ender-3 0.4 nozzle",
    { timeout: 60_000 },
  );
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(plateRow(page, 2)).toBeVisible();
  await expect(page.getByRole("button", { name: /^Filament grouping of plate/ })).toHaveCount(0);
});

test("Custom grouping on one plate is that plate's, slices and saves like OrcaSlicer", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("custom");
  await installBambu(page);
  await importProject(page, plateGroupingProject(`${work}grouping.3mf`));

  // A plate with no grouping of its own is Auto For Flush (PartPlate.cpp:264): the dialog opens on Auto.
  await openGrouping(page, 1, "Auto");
  await expect(dialog(page).getByRole("radio", { name: "Filament-Saving Mode" })).toBeChecked();
  await expect(dialog(page).getByRole("radio", { name: "Convenience Mode" })).toBeDisabled();
  await capsule(page, "Custom").click();
  await expect(dialog(page)).toContainText("We will slice according to this grouping method:");
  await expect(dialog(page)).toContainText("Tip: You can drag the filaments to reassign them to different nozzles.");
  // The switch button swaps the two lists (FilamentMapManualPanel::OnSwitchFilament).
  await dialog(page).getByRole("button", { name: "Switch nozzles", exact: true }).click();
  expect(await nozzle(page, "Left Nozzle")).toEqual([2]);
  expect(await nozzle(page, "Right Nozzle")).toEqual([1]);
  await dialog(page).getByRole("button", { name: "Switch nozzles", exact: true }).click();
  await capsule(page, "Auto").click();
  await groupBothLeft(page);

  await openGrouping(page, 1, "Custom");
  expect(await nozzle(page, "Left Nozzle")).toEqual([1, 2]);
  expect(await nozzle(page, "Right Nozzle")).toEqual([]);
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
  await openGrouping(page, 2, "Auto");
  await cancel(page);

  await selectPlateRow(page, 1);
  await action(page, "Slice plate").click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 240_000 });
  const [gcodeDownload] = await Promise.all([
    page.waitForEvent("download"),
    action(page, "Export G-code file").click(),
  ]);
  expect(gcodeDownload.suggestedFilename()).toBe("grouping_plate_1.gcode");
  const capture = `${work}grouping_plate_1.gcode`;
  await gcodeDownload.saveAs(capture);
  const gcode = readFileSync(capture, "utf8").split("\n");
  // Both filaments on the left nozzle: no nozzle change (the Native witness of this project).
  expect(gcode).toContain("; filament_map = 1,1");
  expect(gcode.filter((line) => line.startsWith("; NOZZLE_CHANGE_START"))).toEqual([]);

  await page.getByRole("link", { name: "Prepare" }).click();
  await page.getByRole("button", { name: "File", exact: true }).click();
  const [projectDownload] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("menuitem", { name: "Save Project", exact: true }).click(),
  ]);
  const saved = `${work}saved.3mf`;
  await projectDownload.saveAs(saved);
  // Save writes the plate's mode, and its maps alongside a Manual mode (bbs_3mf.cpp:8507-8530).
  expect(savedPlateGrouping(saved)).toEqual([
    { filament_map_mode: "Manual", filament_maps: "1 1" },
    { filament_map_mode: "Auto For Flush" },
  ]);

  const source = "the parity oracle environment (web-native-250.env)";
  if (!oraclePath("ARES_ORCA_NATIVE_BIN", "the Native OrcaSlicer binary", source)) return;
  const nativeRoot = mkdtempSync(`${tmpdir()}/ares-web-grouping-`);
  try {
    runParityNextest(
      repositoryRoot,
      "test(runner::web_plate_filament_grouping::browser_plate_grouping_matches_native_on_the_saved_project)",
      {
        ...process.env,
        ARES_BROWSER_GCODE: capture,
        ARES_BROWSER_PROJECT: saved,
        ARES_GUI_CONFIG_LINES: savedGuiConfigLines(saved),
        ARES_REQUIRE_ORCA: "1",
        ARES_PARITY_ARTIFACT_ROOT: nativeRoot,
      },
    );
  } catch (error) {
    const { stdout, stderr } = error as { stdout: string; stderr: string };
    throw new Error(
      `Native on ${saved} differs from ${capture} (Native artifacts ${nativeRoot})\n${stdout}\n${stderr}`,
      {
        cause: error,
      },
    );
  }
});

test("a changed grouping drops only its plate's slice; Cancel and an unchanged OK keep both", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("invalidation");
  await installBambu(page);
  await importProject(page, plateGroupingProject(`${work}grouping.3mf`));
  await sliceAll(page);
  await page.getByRole("link", { name: "Prepare" }).click();
  expect(await unsliced(page)).toEqual([]);

  await openGrouping(page, 1, "Auto");
  await capsule(page, "Custom").click();
  await cancel(page);
  expect(await unsliced(page)).toEqual([]);
  await openGrouping(page, 1, "Auto");
  await ok(page);
  expect(await unsliced(page)).toEqual([]);

  await openGrouping(page, 1, "Auto");
  await groupBothLeft(page);
  expect(await unsliced(page)).toEqual([1]);
});

test("undo restores each plate grouping a snapshot holds", async ({ page }) => {
  test.setTimeout(240_000);
  const work = fresh("undo");
  await installBambu(page);
  await importProject(page, plateGroupingProject(`${work}grouping.3mf`));
  const plate2Lock = page.getByRole("button", { name: "Lock plate 2", exact: true });

  // The grouping takes no snapshot of its own; the lock edits around it do, and each holds the plate's
  // config (PartPlate.hpp:736-759).
  await plate2Lock.click();
  await expect(plate2Lock).toHaveAttribute("aria-pressed", "true");
  await openGrouping(page, 1, "Auto");
  await groupBothLeft(page);
  await plate2Lock.click();
  await expect(plate2Lock).toHaveAttribute("aria-pressed", "false");

  await page.keyboard.press("Control+z");
  await expect(plate2Lock).toHaveAttribute("aria-pressed", "true");
  await openGrouping(page, 1, "Custom");
  expect(await nozzle(page, "Left Nozzle")).toEqual([1, 2]);
  await cancel(page);

  await page.keyboard.press("Control+z");
  await expect(plate2Lock).toHaveAttribute("aria-pressed", "false");
  await openGrouping(page, 1, "Auto");
  await cancel(page);

  await page.keyboard.press("Control+Shift+z");
  await expect(plate2Lock).toHaveAttribute("aria-pressed", "true");
  await openGrouping(page, 1, "Custom");
  await cancel(page);
});

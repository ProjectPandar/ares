// The sidebar's filament grouping panel writes the current plate, as the grouping control of the slice
// button does (FilamentGroupPopup::SetFilamentMapMode, FilamentGroupPopup.cpp:330-345, the plate branches
// at :333-338 and :340, reached with the plate-sync flag tryPopup sets at :303). See
// docs/architecture/web-sidebar-filament-grouping-target.md.
import { mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";
import { oraclePath, runParityNextest } from "./oracleEnv";
import { savedGuiConfigLines } from "./platerOracle";
import { plateGroupingProject } from "./plateGroupingProject";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/sidebar-filament-grouping/", import.meta.url));

const status = (page: Page) => page.getByTestId("status");
const plateRow = (page: Page, id: number) => page.getByRole("treeitem", { name: new RegExp(`^Plate ${id}\\b`) });
/** Selects by the name label: a click at the row's centre lands on the arrange icon, not the row. */
const selectPlateRow = (page: Page, id: number) => plateRow(page, id).locator(".object-name").click();
/** The notebook's SideButtons. */
const action = (page: Page, name: string) => page.getByRole("navigation").getByRole("button", { name, exact: true });

/** The sidebar's grouping panel, which carries the same labels as the plate's dialog. */
const panel = (page: Page) => page.getByTestId("filament-map");
const mode = (page: Page, name: "Filament-Saving Mode" | "Convenience Mode" | "Custom Mode") =>
  // Convenience Mode carries its "(Sync with printer)" note inside the label.
  panel(page).getByRole("radio", { name: new RegExp(`^${name}`) });
/** The nozzle groups of the panel, which only Custom Mode shows. */
const nozzles = (page: Page) => panel(page).getByRole("group");
/** The filament numbers a nozzle group of the panel holds, in order. */
const nozzle = (page: Page, name: "Left Nozzle" | "Right Nozzle") =>
  panel(page)
    .getByRole("group", { name, exact: true })
    .getByRole("button")
    .evaluateAll((items) => items.map((item) => Number(/\d+/.exec(item.textContent!)![0])));
const moveFilament = (page: Page, filament: number, to: "left" | "right") =>
  panel(page)
    .getByRole("button", { name: `Move filament ${filament} to the ${to} nozzle`, exact: true })
    .click();

const dialog = (page: Page) => page.getByRole("dialog", { name: "Filament grouping" });
const groupingIcon = (page: Page, id: number) =>
  page.getByRole("button", { name: `Filament grouping of plate ${id}`, exact: true });
/** The dialog's own nozzle lists, the independent reader of what the panel wrote to the plate. */
const dialogNozzle = (page: Page, name: "Left Nozzle" | "Right Nozzle") =>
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

/** Two plates, each at the Auto For Flush a new plate carries (PartPlate.cpp:264). */
async function openTwoPlates(page: Page, work: string) {
  await installBambu(page);
  await page.getByTestId("import-input").setInputFiles(plateGroupingProject(`${work}grouping.3mf`));
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(panel(page)).toBeVisible();
}

/** Custom Mode in the panel, with filament 2 moved from the right nozzle to the left. */
async function groupBothLeft(page: Page) {
  await mode(page, "Custom Mode").click();
  // The project carries a filament per nozzle of its own (`filament_map` 1,2).
  expect(await nozzle(page, "Left Nozzle")).toEqual([1]);
  expect(await nozzle(page, "Right Nozzle")).toEqual([2]);
  await moveFilament(page, 2, "left");
  expect(await nozzle(page, "Left Nozzle")).toEqual([1, 2]);
  expect(await nozzle(page, "Right Nozzle")).toEqual([]);
}

async function slicePlate(page: Page, id: number, work: string) {
  await selectPlateRow(page, id);
  await action(page, "Slice plate").click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 240_000 });
  const [download] = await Promise.all([page.waitForEvent("download"), action(page, "Export G-code file").click()]);
  expect(download.suggestedFilename()).toBe(`grouping_plate_${id}.gcode`);
  const capture = `${work}grouping_plate_${id}.gcode`;
  await download.saveAs(capture);
  const gcode = readFileSync(capture, "utf8").split("\n");
  return { capture, map: gcode.find((line) => line.startsWith("; filament_map = ")) };
}

/** Clicks the empty corner of plate `index`'s bed in the 3D view, zooming out until it is on screen. */
async function pickPlateBed(page: Page, index: number) {
  const viewport = shownTab(page).getByTestId("viewport");
  const canvas = viewport.locator("canvas");
  const box = (await canvas.boundingBox())!;
  for (let attempt = 0; attempt < 16; attempt += 1) {
    const picks = JSON.parse((await viewport.getAttribute("data-plate-picks")) ?? "[]") as [number, number][];
    const pick = picks[index];
    if (pick && pick[0] >= 0 && pick[0] <= box.width && pick[1] >= 0 && pick[1] <= box.height) {
      await page.mouse.click(box.x + pick[0], box.y + pick[1]);
      return;
    }
    const before = await viewport.getAttribute("data-plate-picks");
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.mouse.wheel(0, 400);
    await expect.poll(() => viewport.getAttribute("data-plate-picks")).not.toBe(before);
  }
  throw new Error(`plate ${index + 1} bed is not visible in the 3D view`);
}

async function saveProject(page: Page, work: string) {
  await page.getByRole("link", { name: "Prepare" }).click();
  await page.getByRole("button", { name: "File", exact: true }).click();
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("menuitem", { name: "Save Project", exact: true }).click(),
  ]);
  const saved = `${work}saved.3mf`;
  await download.saveAs(saved);
  return saved;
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

test("a grouping picked in the sidebar is the current plate's, and the sidebar follows the plate", async ({ page }) => {
  test.setTimeout(240_000);
  const work = fresh("current-plate");
  await openTwoPlates(page, work);

  // A plate with no grouping of its own is Auto For Flush, and Convenience Mode needs a synced machine
  // (FilamentGroupPopup.cpp:283).
  await expect(mode(page, "Filament-Saving Mode")).toBeChecked();
  await expect(mode(page, "Convenience Mode")).toBeDisabled();
  await expect(nozzles(page)).toHaveCount(0);
  await groupBothLeft(page);

  // The plate's own dialog reads back what the panel wrote to plate 1, and plate 2 is untouched.
  await groupingIcon(page, 1).click();
  await expect(dialog(page)).toBeVisible();
  await expect(dialog(page).getByRole("button", { name: "Custom", exact: true })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  expect(await dialogNozzle(page, "Left Nozzle")).toEqual([1, 2]);
  expect(await dialogNozzle(page, "Right Nozzle")).toEqual([]);
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
  await groupingIcon(page, 2).click();
  await expect(dialog(page).getByRole("button", { name: "Auto", exact: true })).toHaveAttribute("aria-pressed", "true");
  await dialog(page).getByRole("button", { name: "Cancel", exact: true }).click();

  // The panel shows the current plate: plate 2 keeps Auto For Flush, and plate 1 its own Custom Mode.
  await selectPlateRow(page, 2);
  await expect(mode(page, "Filament-Saving Mode")).toBeChecked();
  await expect(nozzles(page)).toHaveCount(0);
  await selectPlateRow(page, 1);
  await expect(mode(page, "Custom Mode")).toBeChecked();
  expect(await nozzle(page, "Left Nozzle")).toEqual([1, 2]);
  expect(await nozzle(page, "Right Nozzle")).toEqual([]);
});

test("picking a plate's bed in the 3D view moves the sidebar grouping panel to that plate", async ({ page }) => {
  test.setTimeout(240_000);
  const work = fresh("viewport-pick");
  await openTwoPlates(page, work);
  await groupBothLeft(page);
  await pickPlateBed(page, 1);
  await expect(mode(page, "Filament-Saving Mode")).toBeChecked();
  await expect(nozzles(page)).toHaveCount(0);
  await pickPlateBed(page, 0);
  await expect(mode(page, "Custom Mode")).toBeChecked();
  expect(await nozzle(page, "Left Nozzle")).toEqual([1, 2]);
  expect(await nozzle(page, "Right Nozzle")).toEqual([]);
});

test("a sidebar grouping slices and saves as that plate's own, and matches OrcaSlicer bytes", async ({ page }) => {
  test.setTimeout(900_000);
  const work = fresh("slice");
  await openTwoPlates(page, work);

  // Both filaments on the left nozzle, written through the chips.
  await groupBothLeft(page);
  const plate1 = await slicePlate(page, 1, work);
  const saved = await saveProject(page, work);
  const source = "the parity oracle environment (web-native-250.env)";
  if (oraclePath("ARES_ORCA_NATIVE_BIN", "the Native OrcaSlicer binary", source)) {
    const nativeRoot = mkdtempSync(`${tmpdir()}/ares-web-sidebar-grouping-`);
    try {
      runParityNextest(
        repositoryRoot,
        "test(runner::web_plate_filament_grouping::browser_plate_grouping_matches_native_on_the_saved_project)",
        {
          ...process.env,
          ARES_BROWSER_GCODE: plate1.capture,
          ARES_BROWSER_PROJECT: saved,
          ARES_GUI_CONFIG_LINES: savedGuiConfigLines(saved),
          ARES_REQUIRE_ORCA: "1",
          ARES_PARITY_ARTIFACT_ROOT: nativeRoot,
        },
      );
    } catch (error) {
      const { stdout, stderr } = error as { stdout: string; stderr: string };
      throw new Error(
        `Native on ${saved} differs from ${plate1.capture} (Native artifacts ${nativeRoot})
${stdout}
${stderr}`,
        { cause: error },
      );
    }
  }

  // The plate the panel wrote carries both filaments on the left nozzle. This assertion follows the
  // comparison above, which answers for the whole file and must run either way.
  expect(plate1.map).toBe("; filament_map = 1,1");

  // Save writes the mode of the plate the panel wrote, and its maps beside a Manual mode; the other plate
  // keeps the Auto For Flush it was loaded with (bbs_3mf.cpp:8507-8530).
  expect(savedPlateGrouping(saved)).toEqual([
    { filament_map_mode: "Manual", filament_maps: "1 1" },
    { filament_map_mode: "Auto For Flush" },
  ]);

  // The other plate slices with the Auto For Flush grouping of its own, which is what OrcaSlicer 2.5.0
  // slices the saved project to as well: this plate prints filament 1 alone, so the grouping gives it the
  // right nozzle, and filament 2 keeps the nozzle the project stores for it (`filament_map` 1,2).
  const plate2 = await slicePlate(page, 2, work);
  expect(plate2.map).toBe("; filament_map = 2,2");
});

// A plate's filament sequence: PartPlate's plate settings icon (PartPlate.cpp:2736-2749) opens PlateSettingsDialog
// for that plate (Plater::open_platesettings_dialog, Plater.cpp:23189-23260); its two filament sequence rows.
import { mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { oraclePath, runParityNextest } from "./oracleEnv";
import { plateSequenceProject } from "./plateSequenceProject";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/plate-filament-sequence/", import.meta.url));
/** `MAX_LAYER_VALUE` (PlateSettingsDialog.cpp:33): a range's "End". */
const END = 2147483646;
const FIRST = "First layer filament sequence";
const OTHERS = "Other layer filament sequence";

const status = (page: Page) => page.getByTestId("status");
const plateRow = (page: Page, id: number) => page.getByRole("treeitem", { name: new RegExp(`^Plate ${id}\\b`) });
/** Selects by the name label: a click at the row's centre lands on the arrange icon, not the row. */
const selectPlateRow = (page: Page, id: number) => plateRow(page, id).locator(".object-name").click();
const settingsIcon = (page: Page, id: number) =>
  page.getByRole("button", { name: `Customize plate ${id}`, exact: true });
const dialog = (page: Page) => page.getByRole("dialog", { name: "Plate Settings" });
const choice = (page: Page, row: typeof FIRST | typeof OTHERS) => dialog(page).getByRole("combobox", { name: row });
/** The notebook's SideButtons. */
const action = (page: Page, name: string) => page.getByRole("navigation").getByRole("button", { name, exact: true });
/** The Preview's plate toolbar. */
const thumb = (page: Page, id: number) =>
  page.getByRole("navigation", { name: "Plates" }).getByRole("button", { name: `Plate ${id}`, exact: true });

const firstLayer = (page: Page) => dialog(page).getByRole("list", { name: "First layer filament order" });
const ranges = (page: Page) => dialog(page).getByRole("group", { name: /^Layer range \d+$/ });
const range = (page: Page, index: number) =>
  dialog(page).getByRole("group", { name: `Layer range ${index}`, exact: true });

/** The filament numbers of a drag list, left to right. */
const order = (list: Locator) =>
  list
    .getByRole("listitem")
    .evaluateAll((items) => items.map((item) => Number(/^Filament (\d+)$/.exec(item.getAttribute("aria-label")!)![1])));

/** A range's begin and end: the layer number, "End", or "" for an empty number. */
async function bounds(group: Locator) {
  const bound = async (which: "Begin" | "End") => {
    const kind = await group.getByRole("combobox", { name: `${which} layer`, exact: true }).inputValue();
    if (kind === "End") return "End";
    return group.getByRole("spinbutton", { name: `${which} layer number`, exact: true }).inputValue();
  };
  return [await bound("Begin"), await bound("End")];
}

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

async function openSettings(page: Page, id: number) {
  await settingsIcon(page, id).click();
  await expect(dialog(page)).toBeVisible();
  await expect(plateRow(page, id)).toHaveAttribute("aria-selected", "true");
}

const ok = (page: Page) => dialog(page).getByRole("button", { name: "OK", exact: true }).click();
const cancel = (page: Page) => dialog(page).getByRole("button", { name: "Cancel", exact: true }).click();

/** Moves filament 3 to the front of a drag list with its "Move earlier" button. */
async function filament3First(list: Locator) {
  expect(await order(list)).toEqual([1, 2, 3]);
  await list.getByRole("button", { name: "Move filament 3 earlier", exact: true }).click();
  expect(await order(list)).toEqual([1, 3, 2]);
  await list.getByRole("button", { name: "Move filament 3 earlier", exact: true }).click();
  expect(await order(list)).toEqual([3, 1, 2]);
}

async function sliceAll(page: Page) {
  await action(page, "Slicing options").click();
  await page.getByRole("menuitemradio", { name: "Slice all" }).click();
  await action(page, "Slice all").click();
  await expect(page.getByTestId("slice-plate")).toHaveText("2", { timeout: 300_000 });
  await expect(status(page)).toContainText("Slice complete", { timeout: 300_000 });
}

/** Which plates the Preview's plate toolbar marks "Not sliced". */
async function unsliced(page: Page) {
  await page.getByRole("link", { name: "Preview" }).click();
  const marked: number[] = [];
  for (const id of [1, 2]) if ((await thumb(page, id).textContent())?.includes("Not sliced")) marked.push(id);
  await page.getByRole("link", { name: "Prepare" }).click();
  return marked;
}

async function saveProject(page: Page, path: string) {
  await page.getByRole("link", { name: "Prepare" }).click();
  await page.getByRole("button", { name: "File", exact: true }).click();
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("menuitem", { name: "Save Project", exact: true }).click(),
  ]);
  await download.saveAs(path);
  return path;
}

/** The sequence entries of each saved plate. */
function savedPlateSequences(project: string) {
  const settings = strFromU8(unzipSync(readFileSync(project))["Metadata/model_settings.config"]);
  return (settings.match(/<plate>[\s\S]*?<\/plate>/g) ?? []).map((plate) =>
    Object.fromEntries(
      [...plate.matchAll(/<metadata key="([a-z_]*_print_sequence(?:_nums)?)" value="([^"]*)" ?\/>/g)].map(
        ([, key, value]) => [key, value],
      ),
    ),
  );
}

/** Slices plate 1, exports its G-code, and returns the capture's path and lines. */
async function slicePlate1(page: Page, work: string) {
  await selectPlateRow(page, 1);
  await action(page, "Slicing options").click();
  await page.getByRole("menuitemradio", { name: "Slice plate" }).click();
  await action(page, "Slice plate").click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 300_000 });
  const [download] = await Promise.all([page.waitForEvent("download"), action(page, "Export G-code file").click()]);
  expect(download.suggestedFilename()).toBe("sequence_plate_1.gcode");
  const capture = `${work}sequence_plate_1.gcode`;
  await download.saveAs(capture);
  return { capture, lines: readFileSync(capture, "utf8").split("\n") };
}

/** Plate 1's browser G-code against Native OrcaSlicer on the bytes the browser saved. */
function expectNative(capture: string, saved: string) {
  const source = "the parity oracle environment (web-native-250.env)";
  if (!oraclePath("ARES_ORCA_NATIVE_BIN", "the Native OrcaSlicer binary", source)) return;
  const nativeRoot = mkdtempSync(`${tmpdir()}/ares-web-sequence-`);
  try {
    runParityNextest(
      repositoryRoot,
      "test(runner::web_plate_filament_sequence::browser_plate_sequence_matches_native_on_the_saved_project)",
      {
        ...process.env,
        ARES_BROWSER_GCODE: capture,
        ARES_BROWSER_PROJECT: saved,
        ARES_REQUIRE_ORCA: "1",
        ARES_PARITY_ARTIFACT_ROOT: nativeRoot,
      },
    );
  } catch (error) {
    const { stdout, stderr } = error as { stdout: string; stderr: string };
    throw new Error(
      `Native on ${saved} differs from ${capture} (Native artifacts ${nativeRoot})\n${stdout}\n${stderr}`,
      { cause: error },
    );
  }
}

const fresh = (name: string) => {
  const directory = `${artifacts}${name}/`;
  rmSync(directory, { recursive: true, force: true });
  mkdirSync(directory, { recursive: true });
  return directory;
};

test("a plate's settings icon opens its own filament sequences", async ({ page }) => {
  test.setTimeout(240_000);
  const work = fresh("open");
  await installBambu(page);
  await importProject(page, plateSequenceProject(`${work}sequence.3mf`));
  for (const id of [1, 2]) {
    await expect(settingsIcon(page, id)).toBeVisible();
    await expect(settingsIcon(page, id)).toHaveAttribute("title", "Customize current plate");
  }

  // Plater.cpp:23202-23213: a plate with its own order opens on Customize with it.
  await openSettings(page, 1);
  await expect(choice(page, FIRST)).toHaveValue("Customize");
  expect(await order(firstLayer(page))).toEqual([1, 2, 3]);
  await expect(choice(page, OTHERS)).toHaveValue("Customize");
  await expect(ranges(page)).toHaveCount(1);
  expect(await bounds(range(page, 1))).toEqual(["2", "6"]);
  expect(await order(range(page, 1).getByRole("list", { name: "Filament order" }))).toEqual([1, 2, 3]);
  await cancel(page);
  await expect(dialog(page)).toHaveCount(0);

  // A plate without its own order opens on Auto, which shows no order.
  await openSettings(page, 2);
  await expect(choice(page, FIRST)).toHaveValue("Auto");
  await expect(choice(page, OTHERS)).toHaveValue("Auto");
  await expect(firstLayer(page)).toHaveCount(0);
  await expect(ranges(page)).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
});

test("a customized first layer is that plate's, drops only its slice, and slices and saves like OrcaSlicer", async ({
  page,
}) => {
  test.setTimeout(900_000);
  const work = fresh("customize");
  await installBambu(page);
  await importProject(page, plateSequenceProject(`${work}sequence.3mf`));
  await sliceAll(page);
  await page.getByRole("link", { name: "Prepare" }).click();
  expect(await unsliced(page)).toEqual([]);

  // Cancel, and an OK without a change, keep both slices.
  await openSettings(page, 1);
  await choice(page, FIRST).selectOption("Auto");
  await cancel(page);
  expect(await unsliced(page)).toEqual([]);
  await openSettings(page, 1);
  await ok(page);
  await expect(dialog(page)).toHaveCount(0);
  expect(await unsliced(page)).toEqual([]);

  await openSettings(page, 1);
  await filament3First(firstLayer(page));
  await ok(page);
  await expect(dialog(page)).toHaveCount(0);
  expect(await unsliced(page)).toEqual([1]);
  await openSettings(page, 1);
  expect(await order(firstLayer(page))).toEqual([3, 1, 2]);
  await cancel(page);

  const { capture, lines } = await slicePlate1(page, work);
  expect(lines).toContain("; first_layer_print_sequence = 3,1,2");
  expect(lines).toContain("; other_layers_print_sequence = 2,6,1,2,3");
  const saved = await saveProject(page, `${work}saved.3mf`);
  // bbs_3mf.cpp:8456-8482: the plate's own keys only.
  expect(savedPlateSequences(saved)).toEqual([
    {
      first_layer_print_sequence: "3 1 2",
      other_layers_print_sequence: "2 6 1 2 3",
      other_layers_print_sequence_nums: "1",
    },
    {},
  ]);
  expectNative(capture, saved);
});

test("Auto clears a plate's filament sequences and slices like OrcaSlicer", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("auto");
  await installBambu(page);
  await importProject(page, plateSequenceProject(`${work}sequence.3mf`));

  await openSettings(page, 1);
  await choice(page, FIRST).selectOption("Auto");
  await expect(firstLayer(page)).toHaveCount(0);
  await choice(page, OTHERS).selectOption("Auto");
  await expect(ranges(page)).toHaveCount(0);
  await ok(page);
  await expect(dialog(page)).toHaveCount(0);
  await openSettings(page, 1);
  await expect(choice(page, FIRST)).toHaveValue("Auto");
  await expect(choice(page, OTHERS)).toHaveValue("Auto");
  await cancel(page);

  const { capture, lines } = await slicePlate1(page, work);
  expect(lines).toContain("; first_layer_print_sequence = 0");
  expect(lines).toContain("; other_layers_print_sequence_nums = 0");
  const saved = await saveProject(page, `${work}saved.3mf`);
  // PartPlate.cpp:5641-5682: Auto erases the plate's keys.
  expect(savedPlateSequences(saved)).toEqual([{}, {}]);
  expectNative(capture, saved);
});

test("other-layer ranges are checked, clamped, sorted and saved", async ({ page }) => {
  test.setTimeout(240_000);
  const work = fresh("ranges");
  await installBambu(page);
  await importProject(page, plateSequenceProject(`${work}sequence.3mf`));

  await openSettings(page, 1);
  await dialog(page).getByRole("button", { name: "Add layer range", exact: true }).click();
  await expect(ranges(page)).toHaveCount(2);
  // OtherLayersSeqPanel::append_layer: an added range has no begin, ends at End, and orders 1..N.
  expect(await bounds(range(page, 2))).toEqual(["", "End"]);
  expect(await order(range(page, 2).getByRole("list", { name: "Filament order" }))).toEqual([1, 2, 3]);
  await ok(page);
  const invalid = page.getByRole("alertdialog");
  await expect(invalid).toContainText("Please input layer value (>= 2).");
  await invalid.getByRole("button", { name: "OK", exact: true }).click();
  await expect(invalid).toHaveCount(0);
  await expect(dialog(page)).toBeVisible();

  // A number is clamped to 2 and up (LayerNumberTextInput validate_input_value); a committed number re-sorts.
  const begin = range(page, 2).getByRole("spinbutton", { name: "Begin layer number", exact: true });
  await begin.fill("1");
  await begin.press("Enter");
  expect(await bounds(range(page, 2))).toEqual(["2", "End"]);
  await range(page, 2).getByRole("combobox", { name: "End layer", exact: true }).selectOption("Customize");
  expect(await bounds(range(page, 2))).toEqual(["2", ""]);
  const end = range(page, 2).getByRole("spinbutton", { name: "End layer number", exact: true });
  await end.fill("4");
  await end.press("Enter");
  expect(await bounds(range(page, 1))).toEqual(["2", "4"]);
  expect(await bounds(range(page, 2))).toEqual(["2", "6"]);
  await filament3First(range(page, 1).getByRole("list", { name: "Filament order" }));
  await ok(page);
  await expect(dialog(page)).toHaveCount(0);

  // Delete removes the last range and keeps one (OtherLayersSeqPanel::popup_layer).
  await openSettings(page, 1);
  await expect(ranges(page)).toHaveCount(2);
  const remove = dialog(page).getByRole("button", { name: "Delete last layer range", exact: true });
  await remove.click();
  await expect(ranges(page)).toHaveCount(1);
  expect(await bounds(range(page, 1))).toEqual(["2", "4"]);
  await remove.click();
  await expect(ranges(page)).toHaveCount(1);
  await cancel(page);

  // A new Customize order starts with one range from layer 2 to End.
  await openSettings(page, 2);
  await choice(page, OTHERS).selectOption("Customize");
  await expect(ranges(page)).toHaveCount(1);
  expect(await bounds(range(page, 1))).toEqual(["2", "End"]);
  await ok(page);
  await expect(dialog(page)).toHaveCount(0);

  const saved = await saveProject(page, `${work}saved.3mf`);
  expect(savedPlateSequences(saved)).toEqual([
    {
      first_layer_print_sequence: "1 2 3",
      other_layers_print_sequence: "2 4 3 1 2 2 6 1 2 3",
      other_layers_print_sequence_nums: "2",
    },
    { other_layers_print_sequence: `2 ${END} 1 2 3`, other_layers_print_sequence_nums: "1" },
  ]);
});

test("a mixed filament disables the custom filament sequences", async ({ page }) => {
  test.setTimeout(240_000);
  const work = fresh("mixed");
  await installBambu(page);
  await importProject(page, plateSequenceProject(`${work}mixed.3mf`, { mixed: true }));
  await openSettings(page, 1);
  await expect(choice(page, FIRST)).toBeDisabled();
  await expect(choice(page, OTHERS)).toBeDisabled();
  await expect(dialog(page)).toContainText(
    "The filament list contains mixed filaments. Custom filament sequence will not take effect.",
  );
  await cancel(page);
});

test("undo restores each plate filament sequence a snapshot holds", async ({ page }) => {
  test.setTimeout(240_000);
  const work = fresh("undo");
  await installBambu(page);
  await importProject(page, plateSequenceProject(`${work}sequence.3mf`));
  const plate2Lock = page.getByRole("button", { name: "Lock plate 2", exact: true });

  // The dialog takes no snapshot of its own; the lock edits around it do, and each holds the plate's config
  // (PartPlate.hpp:736-759).
  await plate2Lock.click();
  await expect(plate2Lock).toHaveAttribute("aria-pressed", "true");
  await openSettings(page, 1);
  await filament3First(firstLayer(page));
  await ok(page);
  await expect(dialog(page)).toHaveCount(0);
  await plate2Lock.click();
  await expect(plate2Lock).toHaveAttribute("aria-pressed", "false");

  await page.keyboard.press("Control+z");
  await expect(plate2Lock).toHaveAttribute("aria-pressed", "true");
  await openSettings(page, 1);
  expect(await order(firstLayer(page))).toEqual([3, 1, 2]);
  await cancel(page);

  await page.keyboard.press("Control+z");
  await expect(plate2Lock).toHaveAttribute("aria-pressed", "false");
  await openSettings(page, 1);
  expect(await order(firstLayer(page))).toEqual([1, 2, 3]);
  await cancel(page);

  await page.keyboard.press("Control+Shift+z");
  await expect(plate2Lock).toHaveAttribute("aria-pressed", "true");
  await openSettings(page, 1);
  expect(await order(firstLayer(page))).toEqual([3, 1, 2]);
  await cancel(page);
});

// A plate's own filament order and grouping after a filament is added, deleted or merged in the sidebar
// (PartPlate::update_first_layer_print_sequence, PartPlate.cpp:5683-5724; on_filament_deleted, :5930-5954;
// on_filament_added, :5901-5928). See docs/architecture/web-plate-filament-slot-edits.md.
import { mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { oraclePath, runParityNextest } from "./oracleEnv";
import { plateSequenceProject } from "./plateSequenceProject";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/plate-filament-slot-edits/", import.meta.url));

const status = (page: Page) => page.getByTestId("status");
const settings = (page: Page) => page.getByRole("dialog", { name: "Plate Settings" });
const grouping = (page: Page) => page.getByRole("dialog", { name: "Filament grouping" });
const firstLayer = (page: Page) => settings(page).getByRole("list", { name: "First layer filament order" });
const range = (page: Page) =>
  settings(page)
    .getByRole("group", { name: "Layer range 1", exact: true })
    .getByRole("list", { name: "Filament order" });
/** The notebook's SideButtons. */
const action = (page: Page, name: string) => page.getByRole("navigation").getByRole("button", { name, exact: true });

/** The filament numbers of a list, in order. */
const filaments = (list: Locator) =>
  list
    .getByRole("listitem")
    .evaluateAll((items) =>
      items.map((item) => Number(/\d+/.exec(item.getAttribute("aria-label") ?? item.textContent!)![0])),
    );
const nozzle = (page: Page, name: "Left Nozzle" | "Right Nozzle") =>
  filaments(grouping(page).getByRole("group", { name, exact: true }));

async function openProject(page: Page, work: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({
    timeout: 60_000,
  });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await page
    .getByTestId("import-input")
    .setInputFiles(plateSequenceProject(`${work}orders.3mf`, { thumbnails: "48x48/PNG" }));
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function openSettings(page: Page) {
  await page.getByRole("button", { name: "Customize plate 1", exact: true }).click();
  await expect(firstLayer(page).getByRole("listitem").first()).toBeVisible();
}
const openGrouping = (page: Page) =>
  page.getByRole("button", { name: "Filament grouping of plate 1", exact: true }).click();

async function close(dialog: Locator, button: "OK" | "Cancel") {
  await dialog.getByRole("button", { name: button, exact: true }).click();
  await expect(dialog).toHaveCount(0);
}

/** Sets plate 1's first layer to 3 1 2. Its layers 2 to 6 stay at the file's 1 2 3. */
async function customizeFirstLayer(page: Page) {
  await openSettings(page);
  const earlier = firstLayer(page).getByRole("button", {
    name: "Move filament 3 earlier",
    exact: true,
  });
  await earlier.click();
  await earlier.click();
  expect(await filaments(firstLayer(page))).toEqual([3, 1, 2]);
  await close(settings(page), "OK");
}

async function expectOrders(page: Page, first: number[], others: number[]) {
  await openSettings(page);
  expect(await filaments(firstLayer(page))).toEqual(first);
  expect(await filaments(range(page))).toEqual(others);
  await close(settings(page), "Cancel");
}

async function filamentAction(page: Page, slot: number, ...items: (string | RegExp)[]) {
  await page.getByRole("button", { name: `Filament ${slot} actions`, exact: true }).click();
  for (const name of items) await page.getByRole("menuitem", { name, exact: typeof name === "string" }).click();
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

/** The order and grouping entries of each saved plate. */
function savedPlates(project: string) {
  const text = strFromU8(unzipSync(readFileSync(project))["Metadata/model_settings.config"]);
  return (text.match(/<plate>[\s\S]*?<\/plate>/g) ?? []).map((plate) =>
    Object.fromEntries(
      [
        ...plate.matchAll(
          /<metadata key="([a-z_]*_print_sequence(?:_nums)?|filament_map_mode|filament_maps)" value="([^"]*)" ?\/>/g,
        ),
      ].map(([, key, value]) => [key, value]),
    ),
  );
}

/** Plate 1's browser G-code against Native OrcaSlicer on the bytes the browser saved. */
function expectNative(capture: string, saved: string) {
  const source = "the parity oracle environment (web-native-250.env)";
  if (!oraclePath("ARES_ORCA_NATIVE_BIN", "the Native OrcaSlicer binary", source)) return;
  const nativeRoot = mkdtempSync(`${tmpdir()}/ares-web-slot-edits-`);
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

test("deleting a filament takes it out of a plate's own order, which slices and saves like OrcaSlicer", async ({
  page,
}) => {
  test.setTimeout(600_000);
  const work = fresh("delete");
  await openProject(page, work);
  await customizeFirstLayer(page);
  await filamentAction(page, 1, "Delete");
  await expect(page.getByTestId("filament-swatch-3")).toHaveCount(0);
  // 3 1 2 without 1, and the higher filaments one down; 1 2 3 likewise.
  await expectOrders(page, [2, 1], [1, 2]);

  await action(page, "Slice plate").click();
  await expect(status(page)).toContainText("Slice complete", {
    timeout: 300_000,
  });
  const [download] = await Promise.all([page.waitForEvent("download"), action(page, "Export G-code file").click()]);
  const capture = `${work}orders_plate_1.gcode`;
  await download.saveAs(capture);
  const lines = readFileSync(capture, "utf8").split("\n");
  expect(lines).toContain("; first_layer_print_sequence = 2,1");
  expect(lines).toContain("; other_layers_print_sequence = 2,6,1,2");

  const saved = await saveProject(page, `${work}saved.3mf`);
  expect(savedPlates(saved)).toMatchObject([
    {
      first_layer_print_sequence: "2 1",
      other_layers_print_sequence: "2 6 1 2",
      other_layers_print_sequence_nums: "1",
    },
    {},
  ]);
  expect(savedPlates(saved)[1]).not.toHaveProperty("first_layer_print_sequence");
  expectNative(capture, saved);
});

test("an added filament joins a plate's own order and a merged one leaves it", async ({ page }) => {
  test.setTimeout(240_000);
  const work = fresh("add-merge");
  await openProject(page, work);
  await customizeFirstLayer(page);
  await page.getByRole("button", { name: "Add one filament", exact: true }).click();
  await expect(page.getByTestId("filament-swatch-4")).toBeVisible();
  await expectOrders(page, [3, 1, 2, 4], [1, 2, 3, 4]);

  await filamentAction(page, 1, "Merge with", /^Filament 3:/);
  await expect(page.getByTestId("filament-swatch-4")).toHaveCount(0);
  await expectOrders(page, [2, 1, 3], [1, 2, 3]);
  expect(savedPlates(await saveProject(page, `${work}saved.3mf`))[0]).toMatchObject({
    first_layer_print_sequence: "2 1 3",
    other_layers_print_sequence: "2 6 1 2 3",
  });
});

test("a plate's own grouping follows the filaments that are added and deleted", async ({ page }) => {
  test.setTimeout(240_000);
  const work = fresh("grouping");
  await openProject(page, work);
  await openGrouping(page);
  await grouping(page).getByRole("button", { name: "Custom", exact: true }).click();
  expect(await nozzle(page, "Left Nozzle")).toEqual([1, 2, 3]);
  await grouping(page)
    .getByRole("button", {
      name: "Move filament 1 to the right nozzle",
      exact: true,
    })
    .click();
  expect(await nozzle(page, "Right Nozzle")).toEqual([1]);
  await close(grouping(page), "OK");

  await page.getByRole("button", { name: "Add one filament", exact: true }).click();
  await expect(page.getByTestId("filament-swatch-4")).toBeVisible();
  // The new filament is on the left nozzle (1).
  expect(savedPlates(await saveProject(page, `${work}added.3mf`))[0]).toMatchObject({
    filament_map_mode: "Manual",
    filament_maps: "2 1 1 1",
  });

  await filamentAction(page, 1, "Delete");
  await expect(page.getByTestId("filament-swatch-4")).toHaveCount(0);
  await openGrouping(page);
  await expect(grouping(page).getByRole("button", { name: "Custom", exact: true })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  // The left-nozzle filaments 2 and 3 are now 1 and 2; the object of the deleted filament prints with 1.
  expect(await nozzle(page, "Left Nozzle")).toEqual([1, 2]);
  expect(await nozzle(page, "Right Nozzle")).toEqual([]);
  await close(grouping(page), "Cancel");
  expect(savedPlates(await saveProject(page, `${work}deleted.3mf`))[0]).toMatchObject({
    filament_map_mode: "Manual",
    filament_maps: "1 1 1",
  });
});

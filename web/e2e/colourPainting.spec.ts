// Color Painting's "Remap filaments" (GLGizmoMmuSegmentation.cpp): the selected object's used filaments
// (update_used_filaments, :978-1004), the remap table and its "To:" popup (render_filament_remap_ui,
// :1006-1096), and Remap (remap_filament_assignments, :1097-1184).
import { mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { oraclePath, runParityNextest } from "./oracleEnv";
import { savedGuiConfigLines } from "./platerOracle";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/colour-painting/", import.meta.url));
/**
 * An Ender-3 project with two filaments and one object of two parts, both on filament 1. Each part paints two
 * triangles with filament 1 and two with filament 2, one of them split.
 */
const PAINTED = `${repositoryRoot}tests/parity/painted-beam/painted-split-beam-on.3mf`;

const status = (page: Page) => page.getByTestId("status");
/** The notebook's SideButtons. */
const action = (page: Page, name: string) => page.getByRole("navigation").getByRole("button", { name, exact: true });
const panel = (page: Page) => page.getByRole("region", { name: "Color Painting", exact: true });
const remapNode = (page: Page) => panel(page).getByRole("group", { name: "Remap filaments", exact: true });
const swatch = (page: Page, filament: number) =>
  remapNode(page).getByRole("button", { name: `Filament ${filament}`, exact: true });
const popup = (page: Page) => panel(page).getByRole("group", { name: "To:", exact: true });
const remap = (page: Page) => remapNode(page).getByRole("button", { name: "Remap", exact: true });
const reset = (page: Page) => remapNode(page).getByRole("button", { name: "Reset", exact: true });

function fresh(name: string) {
  const work = `${artifacts}${name}/`;
  rmSync(work, { recursive: true, force: true });
  mkdirSync(work, { recursive: true });
  return work;
}

/**
 * Opens the painted beam with the Creality models installed, so the plater selects the system presets its project
 * names and the Native command line slices the save.
 */
async function openPainted(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Creality models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(PAINTED);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
}

/** Selects the object, opens Color Painting and expands "Remap filaments". */
async function openRemap(page: Page) {
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "two-region-prism" }).first().click();
  await page
    .getByRole("toolbar", { name: "Gizmos" })
    .getByRole("button", { name: "Color Painting", exact: true })
    .click();
  await expect(panel(page)).toBeVisible();
  await panel(page).getByText("Remap filaments", { exact: true }).click();
  await expect(remapNode(page)).toHaveAttribute("open", "");
}

/** The filament numbers of the remap row, in order. */
const usedFilaments = (page: Page) =>
  remapNode(page)
    .getByRole("list")
    .getByRole("button")
    .evaluateAll((buttons) => buttons.map((button) => Number(/\d+$/.exec(button.getAttribute("aria-label")!)![0])));

/** Sets `from`'s target in its "To:" popup, which lists every filament and closes on a pick. */
async function target(page: Page, from: number, to: number, filaments: number) {
  await swatch(page, from).click();
  await expect(popup(page).getByRole("button")).toHaveCount(filaments);
  await popup(page)
    .getByRole("button", { name: `Filament ${to}`, exact: true })
    .click();
  await expect(popup(page)).toHaveCount(0);
}

async function saveProject(page: Page, path: string) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("menuitem", { name: "Save Project", exact: true }).click(),
  ]);
  await download.saveAs(path);
}

async function sliceAndExport(page: Page, path: string) {
  await action(page, "Slice plate").click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 240_000 });
  const [download] = await Promise.all([page.waitForEvent("download"), action(page, "Export G-code file").click()]);
  await download.saveAs(path);
  await page.getByRole("link", { name: "Prepare" }).click();
}

/** Every `<triangle>` element of the project's object models, in model-file order. */
function triangles(project: string) {
  const entries = unzipSync(readFileSync(project));
  return Object.keys(entries)
    .filter((name) => name.startsWith("3D/Objects/"))
    .toSorted()
    .flatMap((name) => strFromU8(entries[name]).match(/<triangle [^>]*>/g) ?? []);
}

/** The object and part `extruder` values the project's model settings hold. */
function extruders(project: string) {
  const settings = strFromU8(unzipSync(readFileSync(project))["Metadata/model_settings.config"]);
  return [...settings.matchAll(/<metadata key="extruder" value="([^"]*)"\/>/g)].map(([, value]) => value);
}

/**
 * `paint_color` with each painted state remapped as `TriangleSelector::remap_triangle_state` re-serializes it.
 * Nibbles are read from the code's end: a node is its split count (low 2 bits) and its special side or state
 * (high 2 bits); a state of 3 or more is 0b11 then a nibble of the state minus 3 (TriangleSelector.cpp:1855-1870).
 */
function remapPaintColor(code: string, remapState: (state: number) => number) {
  const nibbles = [...code].toReversed().map((digit) => Number.parseInt(digit, 16));
  const out: number[] = [];
  let cursor = 0;
  const node = () => {
    const nibble = nibbles[cursor++];
    const split = nibble & 0b11;
    if (split > 0) {
      out.push(nibble);
      for (let child = 0; child <= split; child++) node();
      return;
    }
    let state = nibble >> 2;
    if (state === 3) state = 3 + nibbles[cursor++];
    const mapped = remapState(state);
    if (mapped < 3) out.push(mapped << 2);
    else out.push(0b1100, mapped - 3);
  };
  node();
  expect(cursor, `nibbles of ${code}`).toBe(nibbles.length);
  return out
    .toReversed()
    .map((nibble) => nibble.toString(16).toUpperCase())
    .join("");
}

/** The fixture's triangles with filament 2 painted as filament 3. */
const remappedTriangles = () =>
  triangles(PAINTED).map((triangle) =>
    triangle.replace(
      /paint_color="([0-9A-F]+)"/,
      (_, code: string) => `paint_color="${remapPaintColor(code, (state) => (state === 2 ? 3 : state))}"`,
    ),
  );

function expectNativeSlice(capture: string, saved: string) {
  const source = "the parity oracle environment (web-native-250.env)";
  if (!oraclePath("ARES_ORCA_NATIVE_BIN", "the Native OrcaSlicer binary", source)) return;
  const nativeRoot = mkdtempSync(`${tmpdir()}/ares-web-colour-painting-`);
  try {
    runParityNextest(
      repositoryRoot,
      "test(runner::web_colour_painting::browser_colour_painting_matches_native_on_the_saved_project)",
      {
        ...process.env,
        ARES_BROWSER_GCODE: capture,
        ARES_BROWSER_PROJECT: saved,
        ARES_GUI_CONFIG_LINES: savedGuiConfigLines(saved, "Creality"),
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
}

test("an opened painted object lists its filaments, saves its paint and slices like OrcaSlicer", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("read");
  await openPainted(page);
  await openRemap(page);
  // Both parts are on filament 1 and paint filaments 1 and 2.
  expect(await usedFilaments(page)).toEqual([1, 2]);
  await expect(remap(page)).toBeDisabled();
  await expect(reset(page)).toHaveCount(0);

  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  expect(triangles(saved)).toEqual(triangles(PAINTED));
  const capture = `${work}browser.gcode`;
  await sliceAndExport(page, capture);
  expectNativeSlice(capture, saved);
});

test("Remap moves filament 2's paint to filament 3, saves and slices like OrcaSlicer", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("remap");
  await openPainted(page);
  await page.getByRole("button", { name: "Add one filament", exact: true }).click();
  await openRemap(page);
  expect(await usedFilaments(page)).toEqual([1, 2]);

  await target(page, 2, 3, 3);
  // A swatch with another target shows "n >> m" (:1054-1055); Reset shows with a mapping (:492-498).
  await expect(swatch(page, 2)).toHaveAttribute("title", "2 >> 3");
  await expect(reset(page)).toBeVisible();
  await remap(page).click();
  // The table is the identity again after Remap (:485-489), and the row is refreshed (:1181).
  await expect.poll(() => usedFilaments(page)).toEqual([1, 3]);
  await expect(remap(page)).toBeDisabled();
  await expect(reset(page)).toHaveCount(0);

  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  // The Native GUI save of this remap writes these codes and leaves both extruders at 1.
  expect(triangles(saved)).toEqual(remappedTriangles());
  expect(extruders(saved)).toEqual(["1", "1"]);
  const capture = `${work}browser.gcode`;
  await sliceAndExport(page, capture);
  expectNativeSlice(capture, saved);
});

test("undo restores the paint a remap changed, and redo remaps it again", async ({ page }) => {
  test.setTimeout(240_000);
  const work = fresh("undo");
  await openPainted(page);
  await page.getByRole("button", { name: "Add one filament", exact: true }).click();
  await openRemap(page);
  await target(page, 2, 3, 3);
  await remap(page).click();
  await expect.poll(() => usedFilaments(page)).toEqual([1, 3]);

  // Remap takes one snapshot (:1124-1126): one undo returns to the three-filament project before it.
  await page.keyboard.press("Control+z");
  await expect.poll(() => usedFilaments(page)).toEqual([1, 2]);
  const undone = `${work}undone.3mf`;
  await saveProject(page, undone);
  expect(triangles(undone)).toEqual(triangles(PAINTED));

  await page.keyboard.press("Control+Shift+z");
  await expect.poll(() => usedFilaments(page)).toEqual([1, 3]);
  const redone = `${work}redone.3mf`;
  await saveProject(page, redone);
  expect(triangles(redone)).toEqual(remappedTriangles());
});

test("an identity table cannot be applied and keeps the slice and the undo stack", async ({ page }) => {
  test.setTimeout(400_000);
  await openPainted(page);
  await action(page, "Slice plate").click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 240_000 });
  await page.getByRole("link", { name: "Prepare" }).click();
  await openRemap(page);

  // Picking a filament's own target keeps the identity: Remap stays disabled (:473-484).
  await target(page, 2, 2, 2);
  await expect(swatch(page, 2)).not.toHaveAttribute("title");
  await expect(remap(page)).toBeDisabled();
  await expect(reset(page)).toHaveCount(0);

  // Reset returns a mapping to the identity without applying it (:492-498).
  await target(page, 2, 1, 2);
  await expect(remap(page)).toBeEnabled();
  await reset(page).click();
  await expect(swatch(page, 2)).not.toHaveAttribute("title");
  await expect(remap(page)).toBeDisabled();

  await expect(status(page)).toContainText("Slice complete");
  // No snapshot was taken: undo has nothing to restore.
  await page.keyboard.press("Control+z");
  expect(await usedFilaments(page)).toEqual([1, 2]);
  await expect(status(page)).toContainText("Slice complete");
});

// The painted-beam project in Color Painting: opening it with the Creality models installed, saving and slicing it,
// and comparing the browser slice with the Native command-line slice of the browser's save.
import { mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { downloadProjectFile } from "./projectDownload";
import { strFromU8, unzipSync } from "fflate";
import { oraclePath, runParityNextest } from "./oracleEnv";
import { savedGuiConfigLines } from "./platerOracle";
import { shownTab } from "./shownTab";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
/**
 * An Ender-3 project with two filaments and one object of two parts, both on filament 1. Each part paints two
 * triangles with filament 1 and two with filament 2, one of them split.
 */
export const PAINTED = `${repositoryRoot}tests/parity/painted-beam/painted-split-beam-on.3mf`;

export const status = (page: Page) => page.getByTestId("status");
/** The notebook's SideButtons. */
export const action = (page: Page, name: string) =>
  page.getByRole("navigation").getByRole("button", { name, exact: true });
export const panel = (page: Page) => page.getByRole("region", { name: "Color Painting", exact: true });
export const remapNode = (page: Page) => panel(page).getByRole("group", { name: "Remap filaments", exact: true });

/** An empty artifact directory `name` under `target/web-e2e/<suite>/`. */
export function fresh(suite: string, name: string) {
  const work = fileURLToPath(new URL(`../../target/web-e2e/${suite}/${name}/`, import.meta.url));
  rmSync(work, { recursive: true, force: true });
  mkdirSync(work, { recursive: true });
  return work;
}

/**
 * Opens the painted beam with the Creality models installed, so the plater selects the system presets its project
 * names and the Native command line slices the save.
 */
export async function openPainted(page: Page) {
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
export async function openRemap(page: Page) {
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
export const usedFilaments = (page: Page) =>
  remapNode(page)
    .getByRole("list")
    .getByRole("button")
    .evaluateAll((buttons) => buttons.map((button) => Number(/\d+$/.exec(button.getAttribute("aria-label")!)![0])));

export async function saveProject(page: Page, path: string) {
  await downloadProjectFile(page, path);
}

export async function sliceAndExport(page: Page, path: string) {
  await action(page, "Slice plate").click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 240_000 });
  const [download] = await Promise.all([page.waitForEvent("download"), action(page, "Export G-code file").click()]);
  await download.saveAs(path);
  await page.getByRole("link", { name: "Prepare" }).click();
}

/** Every `<triangle>` element of the project's object models, in model-file order. */
/** The painted timestamps per object volume: a value that changes whenever that paint channel changes. */
export async function paintStamps(page: Page) {
  return (await shownTab(page).locator(".viewport").getAttribute("data-paint")) ?? "[]";
}

/** Waits for the next paint edit or undo/redo to change the scene's paint timestamps. */
export async function expectPaintChanged(page: Page, before: string) {
  await expect.poll(() => paintStamps(page), { timeout: 30_000 }).not.toBe(before);
}

export function triangles(project: string) {
  const entries = unzipSync(readFileSync(project));
  return Object.keys(entries)
    .filter((name) => name.startsWith("3D/Objects/"))
    .toSorted()
    .flatMap((name) => strFromU8(entries[name]).match(/<triangle [^>]*>/g) ?? []);
}

/** The painted timestamps per object volume: a value that changes whenever that paint channel changes. */
export async function paintStamps(page: Page) {
  return (await shownTab(page).locator(".viewport").getAttribute("data-paint")) ?? "[]";
}

/** Waits for the next paint edit or undo/redo to change the scene's paint timestamps. */
export async function expectPaintChanged(page: Page, before: string) {
  await expect.poll(() => paintStamps(page)).not.toBe(before);
}

/** The browser slice `capture` equals the Native command-line slice of the browser's save `saved`, whole G-code. */
export function expectNativeSlice(capture: string, saved: string) {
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

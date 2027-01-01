import { basename } from "node:path";
// Shared steps of the mixed filament specs: the X1C project with three Bambu PLA Basic, the sidebar's Mixed
// Filament panel and dialog, Save, slicing, and the Native comparison of the browser G-code.
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { downloadProjectFile } from "./projectDownload";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { oraclePath, runParityNextest } from "./oracleEnv";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const source = fileURLToPath(
  new URL("../../tests/parity/mixed-filament-runtime/physical-control.3mf", import.meta.url),
);
const PROJECT_CONFIG = "Metadata/project_settings.config";

export type Config = Record<string, string | string[]>;

export const status = (page: Page) => page.getByTestId("status");
export const addButton = (page: Page) => page.getByRole("button", { name: "Add Mixed Filament", exact: true });
export const mixedDialog = (page: Page, title: "Add Mixed Filament" | "Edit Mixed Filament") =>
  page.getByRole("dialog", { name: title });
export const panel = (page: Page) => page.getByRole("region", { name: "Mixed Filament", exact: true });
export const swatch = (page: Page, slot: number) => page.getByTestId(`filament-swatch-${slot}`);
const action = (page: Page, name: string) => page.getByRole("navigation").getByRole("button", { name, exact: true });

/** A fresh directory `name` under the spec's artifacts. */
export function fresh(artifacts: string, name: string) {
  const directory = `${artifacts}${name}/`;
  rmSync(directory, { recursive: true, force: true });
  mkdirSync(directory, { recursive: true });
  return directory;
}

/** `physical-control.3mf` with `edit` applied to its project config. */
export function project(path: string, edit: (config: Config) => void) {
  const entries = unzipSync(readFileSync(source));
  const config = JSON.parse(strFromU8(entries[PROJECT_CONFIG]!)) as Config;
  edit(config);
  entries[PROJECT_CONFIG] = strToU8(JSON.stringify(config, null, 4));
  writeFileSync(path, zipSync(entries));
  return path;
}

export async function installBambu(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
}

/** File → "Open Project…"; the title names the file once it is open. With modified presets the page asks first (`Plater.cpp:16213-16215`). */
export async function openFile(page: Page, path: string, { discard = false } = {}) {
  await page.getByTestId("project-input").setInputFiles(path);
  if (discard)
    await page
      .getByRole("dialog", { name: "Load project" })
      .getByRole("button", { name: "Discard", exact: true })
      .click();
  await expect(page.locator(".titlebar-title")).toContainText(basename(path, ".3mf"), { timeout: 60_000 });
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
}

export async function openProject(page: Page, path: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
}

export interface MixedChoice {
  /** Selected in row order; a row's combo omits the other row's filament. */
  rows?: { row: 1 | 2; slot: number }[];
  /** The first component's typed ratio. */
  ratio?: string;
}

/** Makes the dialog's choices and OKs. */
export async function chooseMixed(dialog: Locator, choice: MixedChoice) {
  for (const { row, slot } of choice.rows ?? []) {
    await dialog.getByRole("combobox", { name: `Filament ${row}`, exact: true }).selectOption(`${slot}`);
  }
  if (choice.ratio) {
    const ratio = dialog.getByRole("textbox", { name: "Filament 1 ratio", exact: true });
    await ratio.fill(choice.ratio);
    await ratio.press("Enter");
  }
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
}

/** Opens Add Mixed Filament, makes the choices and OKs. */
export async function addMixed(page: Page, choice: MixedChoice = {}) {
  await addButton(page).click();
  await expect(mixedDialog(page, "Add Mixed Filament")).toBeVisible();
  await chooseMixed(mixedDialog(page, "Add Mixed Filament"), choice);
}

/** The cube's Change Filament to `slot`. */
export async function assignCube(page: Page, slot: number) {
  await page
    .getByTestId("object-list")
    .getByRole("treeitem")
    .filter({ hasText: "cube0.stl" })
    .first()
    .getByRole("button", { name: "Edit filament for cube0.stl", exact: true })
    .click();
  await page.getByRole("menuitemradio", { name: `Filament ${slot}`, exact: true }).click();
}

export const rgb = (hex: string) =>
  `rgb(${[1, 3, 5].map((index) => Number.parseInt(hex.slice(index, index + 2), 16)).join(", ")})`;

export async function saveProject(page: Page, path: string) {
  await downloadProjectFile(page, path);
  return JSON.parse(strFromU8(unzipSync(readFileSync(path))[PROJECT_CONFIG]!)) as Config;
}

export async function slicePlate(page: Page, path: string) {
  await action(page, "Slice plate").click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 300_000 });
  const [download] = await Promise.all([page.waitForEvent("download"), action(page, "Export G-code file").click()]);
  await download.saveAs(path);
  return readFileSync(path, "utf8");
}

/** The tools of the G-code's tool changes, in order; BBL's special T commands are not changes (GCodeProcessor.cpp:7128-7134). */
export const toolChanges = (gcode: string) =>
  [...gcode.matchAll(/^T(\d+)\s*$/gm)]
    .map(([, tool]) => Number(tool))
    .filter((tool) => ![255, 1000, 1001, 1100, 65279, 65535].includes(tool));

/** The browser G-code against Native OrcaSlicer on the bytes the browser saved. */
export function expectNative(capture: string, saved: string) {
  const env = "the parity oracle environment (web-native-250.env)";
  if (!oraclePath("ARES_ORCA_NATIVE_BIN", "the Native OrcaSlicer binary", env)) return;
  const nativeRoot = mkdtempSync(`${tmpdir()}/ares-web-mixed-`);
  try {
    runParityNextest(
      repositoryRoot,
      "test(runner::web_mixed_filament_add::browser_mixed_filament_matches_native_on_the_saved_project)",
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

/** The config keys whose values differ between two saves. */
export const changedKeys = (before: Config, after: Config) =>
  [...new Set([...Object.keys(before), ...Object.keys(after)])]
    .filter((key) => JSON.stringify(before[key]) !== JSON.stringify(after[key]))
    .sort();

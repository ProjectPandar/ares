// A new project selects its IDEX/IQEX modes from the edited printer/process presets, not the opened file.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { browserGcodeForHeadlessComparison } from "./browserHeadlessGcode";
import { normalize } from "./orcaGcode";
import { withoutCliGroups } from "./platerExport";
import { nativeSelection } from "./presetSelectOracle";
import { choose } from "./presetSliceHelpers";
import { cstyle, setConfigLine, withGuiProjectOptions, withSelectedPresets } from "./selectedPresetLines";
import { shownTab } from "./shownTab";

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = `${root}target/web-e2e/plate-modes-new-project/`;
type Icon = { plate: number; action: string; id: number; x: number; y: number; tooltip: string };
const viewport = (page: Page) => shownTab(page).getByTestId("viewport").first();
const icons = async (page: Page): Promise<Icon[]> =>
  JSON.parse((await viewport(page).getAttribute("data-plate-icons")) ?? "[]") as Icon[];
async function icon(page: Page, action: string) {
  await expect
    .poll(async () => (await icons(page)).some((item) => item.plate === 0 && item.action === action))
    .toBe(true);
  return (await icons(page)).find((item) => item.plate === 0 && item.action === action)!;
}
async function point(page: Page, action: string) {
  const item = await icon(page, action);
  const box = (await viewport(page).locator("canvas").boundingBox())!;
  return { x: box.x + item.x, y: box.y + item.y, item };
}
async function clickIcon(page: Page, action: string) {
  const at = await point(page, action);
  await page.mouse.click(at.x, at.y);
}
async function hoverIcon(page: Page, action: string) {
  const at = await point(page, action);
  await page.mouse.move(at.x, at.y);
  return at.item;
}
const imexTip = (text: string) => `IDEX/IQEX mode: ${text} (left-click to cycle, right-click for menu)`;

/** The original 2.5.5 window path for the saved project, with the Vivedino models installed. */
async function expectNative(page: Page, capture: string, saved: string, directory: string) {
  const selection = nativeSelection(
    process.env.ARES_ORCA_PRESET_SELECT_BIN!,
    `${directory}selection/`,
    saved,
    ["Vivedino"],
    { wizard: { Vivedino: { "Xplorer IDEX": ["0.4"], "Xplorer Single": ["0.4"] } } },
  );
  const full = JSON.parse(selection.full_fff_config) as Record<string, unknown>;
  const entries = unzipSync(readFileSync(saved));
  const savedConfig = JSON.parse(strFromU8(entries["Metadata/project_settings.config"]!)) as Record<string, unknown>;
  const differences = full.different_settings_to_system ?? savedConfig.different_settings_to_system;
  const comparison = withGuiProjectOptions(saved, selection, `${directory}reference/`);
  const nativeDir = `${directory}native/`;
  mkdirSync(nativeDir, { recursive: true });
  execFileSync(`${root}scripts/orca-parity.sh`, ["--slice", "0", "--outputdir", nativeDir, comparison], {
    cwd: root,
    encoding: "utf8",
    env: { ...process.env, ORCA_REPLAY_CPU: process.env.ORCA_REPLAY_CPU ?? "4" },
  });
  const native = readFileSync(`${nativeDir}plate_1.gcode`, "utf8");
  const lines = withSelectedPresets(normalize(native, "OrcaSlicer"), selection).split("\n");
  const expected = full.different_settings_to_system as string[] | undefined;
  setConfigLine(lines, "different_settings_to_system", expected ? cstyle(expected) : undefined);
  const inherits = full.inherits_group as string[] | undefined;
  setConfigLine(lines, "inherits_group", inherits ? cstyle(inherits) : undefined);
  setConfigLine(lines, "thumbnails", full.thumbnails as string);
  const inside = Object.keys(entries)
    .filter((name) => /^Metadata\/filament_settings_\d+\.config$/.test(name))
    .map((name) => (JSON.parse(strFromU8(entries[name]!)) as { name: string }).name);
  const own = savedConfig.filament_settings_id as string[];
  const filaments = (full.filament_settings_id as string[]).map((name, slot) =>
    inside.includes(own[slot]!) ? own[slot]! : name,
  );
  setConfigLine(lines, "filament_settings_id", cstyle(filaments));
  const reference = withoutCliGroups(lines.join("\n"), {
    ...selection,
    full_fff_config: JSON.stringify({
      ...full,
      ...(differences ? { different_settings_to_system: differences } : {}),
    }),
  });
  const browser = normalize(readFileSync(capture, "utf8"), "Ares");
  expect(await browserGcodeForHeadlessComparison(page, browser, reference)).toBe(reference);
}

async function openNew(page: Page) {
  await page.goto("/?probes=1");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(`${root}tests/parity/cube10.stl`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Vivedino models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await choose(page, "Printer preset", "System presets", "Xplorer IDEX");
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toHaveAttribute(
    "title",
    "Xplorer IDEX 0.4 nozzle",
  );
  const positionX = page.getByRole("textbox", { name: "Position X", exact: true });
  await positionX.fill("150");
  await positionX.press("Enter");
  await expect(positionX).toHaveValue("150.00");
}
test("new project with Xplorer IDEX follows the edited presets and slices copy like OrcaSlicer", async ({ page }) => {
  test.setTimeout(300_000);
  const work = `${artifacts}new-project/`;
  mkdirSync(work, { recursive: true });
  await openNew(page);

  // The icon shows for the chosen printer; one click stores copy.
  await expect.poll(async () => (await icons(page)).some(({ action }) => action === "imexMode")).toBe(true);
  await expect.poll(async () => (await hoverIcon(page, "imexMode")).tooltip).toBe(imexTip("Primary"));
  await clickIcon(page, "imexMode");
  await expect.poll(async () => (await hoverIcon(page, "imexMode")).tooltip).toBe(imexTip("copy"));
  await page.screenshot({ path: `${work}copy.png` });

  // Complete G-code of copy equals the original window's for the same state.
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 300_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  const capture = `${work}plate_1.gcode`;
  await download.saveAs(capture);
  expect(readFileSync(capture, "utf8")).toContain("SET_PRINT_MODE MODE=COPY");

  // Save the project, and compare with the original 2.5.5 window path on the same state.
  const saved = `${work}saved.3mf`;
  await page.getByRole("button", { name: "File", exact: true }).click();
  const saveAs = page.getByRole("menuitem", { name: "Save Project as…", exact: true });
  await saveAs.click();
  const dialog = page.getByRole("dialog", { name: "Save file as" });
  const [project] = await Promise.all([
    page.waitForEvent("download", { timeout: 180_000 }),
    dialog.getByRole("button", { name: "Save", exact: true }).click(),
  ]);
  await project.saveAs(saved);
  if (process.env.ARES_ORCA_PRESET_SELECT_BIN) await expectNative(page, capture, saved, work);

  // Undo returns the plate to stored Primary.
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await page.keyboard.press("Control+z");
  await expect.poll(async () => (await hoverIcon(page, "imexMode")).tooltip).toBe(imexTip("Primary"));

  // Process preset imex_parallel_mode=copy is named after the stored Primary.
  const processPreset = `${work}Xplorer Copy Mode.json`;
  writeFileSync(
    processPreset,
    JSON.stringify({
      type: "process",
      print_settings_id: ["Xplorer Copy Mode"],
      name: "Xplorer Copy Mode",
      from: "User",
      inherits: "0.20mm Standard @Xplorer 0.4",
      imex_parallel_mode: "copy",
      version: "2.5.5.0",
    }),
  );
  await page.getByTestId("preset-import-input").setInputFiles(processPreset);
  const importResult = page.getByRole("dialog", { name: "Import result", exact: true });
  await expect(importResult).toBeVisible();
  await importResult.getByRole("button", { name: "OK", exact: true }).click();
  await expect(importResult).toHaveCount(0);
  await choose(page, "Process preset", "User presets", "Xplorer Copy Mode");
  await expect
    .poll(async () => (await hoverIcon(page, "imexMode")).tooltip)
    .toBe(imexTip("Primary (process preset: copy)"));

  // Another printer without IDEX hides the icon; returning restores the icon and stored mode.
  await clickIcon(page, "imexMode");
  await expect.poll(async () => (await hoverIcon(page, "imexMode")).tooltip).toBe(imexTip("copy"));
  await choose(page, "Printer preset", "System presets", "Xplorer Single");
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toHaveAttribute(
    "title",
    "Xplorer Single 0.4 nozzle",
    { timeout: 60_000 },
  );
  await expect.poll(async () => (await icons(page)).some(({ action }) => action === "imexMode")).toBe(false);
  await choose(page, "Printer preset", "System presets", "Xplorer IDEX");
  await expect.poll(async () => (await hoverIcon(page, "imexMode")).tooltip).toBe(imexTip("copy"));
});

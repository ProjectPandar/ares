// Add Mixed Filament: the sidebar button (Plater.cpp:3435-3457, shown by update_mixed_filament_list, :4358-4391),
// MixedFilamentDialog, and the slot create_mixed_filament_from_result writes (Plater.cpp:5042-5139).
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { oraclePath, runParityNextest } from "./oracleEnv";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/mixed-filament-add/", import.meta.url));
const source = fileURLToPath(
  new URL("../../tests/parity/mixed-filament-runtime/physical-control.3mf", import.meta.url),
);
const PROJECT_CONFIG = "Metadata/project_settings.config";

type Config = Record<string, string | string[]>;

const status = (page: Page) => page.getByTestId("status");
const addButton = (page: Page) => page.getByRole("button", { name: "Add Mixed Filament", exact: true });
const dialog = (page: Page) => page.getByRole("dialog", { name: "Add Mixed Filament" });
const panel = (page: Page) => page.getByRole("region", { name: "Mixed Filament", exact: true });
const swatch = (page: Page, slot: number) => page.getByTestId(`filament-swatch-${slot}`);
const action = (page: Page, name: string) => page.getByRole("navigation").getByRole("button", { name, exact: true });

const fresh = (name: string) => {
  const directory = `${artifacts}${name}/`;
  rmSync(directory, { recursive: true, force: true });
  mkdirSync(directory, { recursive: true });
  return directory;
};

/** `physical-control.3mf` with `edit` applied to its project config. */
function project(path: string, edit: (config: Config) => void) {
  const entries = unzipSync(readFileSync(source));
  const config = JSON.parse(strFromU8(entries[PROJECT_CONFIG]!)) as Config;
  edit(config);
  entries[PROJECT_CONFIG] = strToU8(JSON.stringify(config, null, 4));
  writeFileSync(path, zipSync(entries));
  return path;
}

async function openProject(page: Page, path: string) {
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

/** Opens the dialog, picks the components and the first one's typed ratio, and OKs. */
async function addMixed(page: Page, choice: { components?: [number, number]; ratio?: string } = {}) {
  await addButton(page).click();
  await expect(dialog(page)).toBeVisible();
  if (choice.components) {
    await dialog(page)
      .getByRole("combobox", { name: "Filament 1", exact: true })
      .selectOption(`${choice.components[0]}`);
    await dialog(page)
      .getByRole("combobox", { name: "Filament 2", exact: true })
      .selectOption(`${choice.components[1]}`);
  }
  if (choice.ratio) {
    const ratio = dialog(page).getByRole("textbox", { name: "Filament 1 ratio", exact: true });
    await ratio.fill(choice.ratio);
    await ratio.press("Enter");
  }
  await dialog(page).getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog(page)).toHaveCount(0);
}

const rgb = (hex: string) =>
  `rgb(${[1, 3, 5].map((index) => Number.parseInt(hex.slice(index, index + 2), 16)).join(", ")})`;

async function saveProject(page: Page, path: string) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("menuitem", { name: "Save Project", exact: true }).click(),
  ]);
  await download.saveAs(path);
  return JSON.parse(strFromU8(unzipSync(readFileSync(path))[PROJECT_CONFIG]!)) as Config;
}

async function slicePlate(page: Page, path: string) {
  await action(page, "Slice plate").click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 300_000 });
  const [download] = await Promise.all([page.waitForEvent("download"), action(page, "Export G-code file").click()]);
  await download.saveAs(path);
  return readFileSync(path, "utf8");
}

/** The tools of the G-code's tool changes, in order; BBL's special T commands are not changes (GCodeProcessor.cpp:7128-7134). */
const toolChanges = (gcode: string) =>
  [...gcode.matchAll(/^T(\d+)\s*$/gm)]
    .map(([, tool]) => Number(tool))
    .filter((tool) => ![255, 1000, 1001, 1100, 65279, 65535].includes(tool));

/** The browser G-code against Native OrcaSlicer on the bytes the browser saved. */
function expectNative(capture: string, saved: string) {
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

test("a mixed filament of 1 and 2 copies slot 1, slices alternating layers, and matches OrcaSlicer", async ({
  page,
}) => {
  test.setTimeout(900_000);
  const work = fresh("add");
  // Slot 3 on another preset: the new slot takes components[0]'s preset (Plater.cpp:5126-5127), not the last.
  const input = project(`${work}matte.3mf`, (config) => {
    (config.filament_settings_id as string[])[2] = "Bambu PLA Matte @BBL X1C";
    (config.filament_density as string[])[2] = "1.32";
  });
  await openProject(page, input);
  await expect(panel(page)).toHaveCount(0);

  await addButton(page).click();
  await expect(dialog(page)).toContainText("1 50% + 2 50%");
  await expect(dialog(page).getByRole("combobox", { name: "Filament 1", exact: true })).toHaveValue("1");
  await expect(dialog(page).getByRole("combobox", { name: "Filament 2", exact: true })).toHaveValue("2");
  // rebuild_all_combos (MixedFilamentDialog.cpp:1287-1340): a combo omits the other row's filament.
  await expect(dialog(page).getByRole("combobox", { name: "Filament 1", exact: true }).locator("option")).toHaveText([
    /^1\b/,
    /^3\b/,
  ]);
  await dialog(page).getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog(page)).toHaveCount(0);

  // The polynomial blend: neither colour is in the measured table.
  await expect(swatch(page, 4)).toHaveCSS("background-color", rgb("#80BB22"));
  await expect(panel(page)).toContainText("1 50% + 2 50%");
  await expect(addButton(page)).toHaveCount(0);

  await page
    .getByTestId("object-list")
    .getByRole("treeitem")
    .filter({ hasText: "cube0.stl" })
    .first()
    .getByRole("button", { name: "Edit filament for cube0.stl", exact: true })
    .click();
  await page.getByRole("menuitemradio", { name: "Filament 4", exact: true }).click();

  const capture = `${work}plate_1.gcode`;
  const gcode = await slicePlate(page, capture);
  const changes = toolChanges(gcode);
  expect(new Set(changes)).toEqual(new Set([0, 1]));
  expect(changes.length).toBeGreaterThan(10);
  expect(changes.every((tool, index) => index === 0 || tool !== changes[index - 1])).toBe(true);

  const saved = `${work}saved.3mf`;
  const config = await saveProject(page, saved);
  expect(config.filament_colour).toEqual(["#F2754E", "#00FF00", "#96A53B", "#80BB22"]);
  expect(config.filament_multi_colour).toEqual(["#F2754E", "#00FF00", "#96A53B", "#80BB22"]);
  expect((config.filament_colour_type as string[])[3]).toBe("1");
  expect(config.filament_is_mixed).toEqual(["0", "0", "0", "1"]);
  expect(config.filament_mixed_components).toEqual(["", "", "", "1,2"]);
  expect(config.filament_mixed_sublayer_ratios).toEqual(["", "", "", "0.5000,0.5000"]);
  expect(config.filament_mixed_gradient).toEqual(["0", "0", "0", "0"]);
  expect(config.filament_settings_id).toEqual([
    "Bambu PLA Basic @BBL X1C",
    "Bambu PLA Basic @BBL X1C",
    "Bambu PLA Matte @BBL X1C",
    "Bambu PLA Basic @BBL X1C",
  ]);
  expect(config.filament_density).toEqual(["1.26", "1.26", "1.32", "1.26"]);
  // update_multi_material_filament_presets (PresetBundle.cpp:8623-8669): vector[2i] + vector[2j+1], no auto_calc.
  expect((config.flush_volumes_matrix as string[]).map(Number)).toEqual([
    0, 280, 280, 280, 280, 0, 280, 280, 280, 280, 0, 280, 280, 280, 280, 0,
  ]);
  expect(config.flush_volumes_vector).toHaveLength(8);
  expectNative(capture, saved);
});

test("measured and interpolated colours follow the recipe table, and undo removes the mixed slot", async ({ page }) => {
  test.setTimeout(300_000);
  const work = fresh("table");
  const input = project(`${work}table.3mf`, (config) => {
    config.filament_colour = ["#F4EE2A", "#FFFFFF", "#0086D6"];
  });
  await openProject(page, input);

  // Yellow 33% + White 67%: interpolated between anchors that tie on ratio, in libstdc++ std::sort's order.
  await addMixed(page, { ratio: "33%" });
  await expect(panel(page)).toContainText("1 33% + 2 67%");
  await expect(swatch(page, 4)).toHaveCSS("background-color", rgb("#E1DE61"));
  await page.keyboard.press("Control+z");
  await expect(swatch(page, 4)).toHaveCount(0);
  await expect(panel(page)).toHaveCount(0);
  await expect(addButton(page)).toBeVisible();

  // Cyan + Yellow 50/50: a measured entry, matched whatever the components' order.
  await addMixed(page, { components: [3, 1] });
  await expect(panel(page)).toContainText("3 50% + 1 50%");
  await expect(swatch(page, 4)).toHaveCSS("background-color", rgb("#59AA56"));
  await page.keyboard.press("Control+z");
  await expect(swatch(page, 4)).toHaveCount(0);

  // Cyan 33% + Yellow 67%: Lab interpolation between the 30/70 and 35/65 entries.
  await addMixed(page, { components: [3, 1], ratio: "33" });
  await expect(swatch(page, 4)).toHaveCSS("background-color", rgb("#74B345"));
  const config = await saveProject(page, `${work}saved.3mf`);
  expect(config.filament_mixed_components).toEqual(["", "", "", "3,1"]);
  expect(config.filament_mixed_sublayer_ratios).toEqual(["", "", "", "0.3300,0.6700"]);
});

test("the ratio clamps to 10..90 and the button needs two physical filaments", async ({ page }) => {
  test.setTimeout(240_000);
  const work = fresh("limits");
  await openProject(
    page,
    project(`${work}control.3mf`, () => {}),
  );

  // apply_manual_ratio (MixedFilamentDialog.cpp:349-376): MIN_COMPONENT_RATIO 10.
  await addButton(page).click();
  const ratio = dialog(page).getByRole("textbox", { name: "Filament 1 ratio", exact: true });
  await ratio.fill("95%");
  await ratio.press("Enter");
  await expect(dialog(page)).toContainText("1 90% + 2 10%");
  await ratio.fill("3");
  await ratio.press("Enter");
  await expect(dialog(page)).toContainText("1 10% + 2 90%");
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
  await expect(swatch(page, 4)).toHaveCount(0);

  const removeLast = page.getByRole("button", { name: "Remove last filament", exact: true });
  await removeLast.click();
  await expect(swatch(page, 3)).toHaveCount(0);
  await expect(addButton(page)).toBeVisible();
  await removeLast.click();
  await expect(swatch(page, 2)).toHaveCount(0);
  await expect(addButton(page)).toHaveCount(0);
});

// Add Mixed Filament: the sidebar button (Plater.cpp:3435-3457, shown by update_mixed_filament_list, :4358-4391),
// MixedFilamentDialog, and the slot create_mixed_filament_from_result writes (Plater.cpp:5042-5139).
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import {
  addButton,
  addMixed,
  assignCube,
  expectNative,
  fresh,
  mixedDialog,
  openProject,
  panel,
  project,
  rgb,
  saveProject,
  slicePlate,
  swatch,
  toolChanges,
} from "./mixedFilamentProject";

const artifacts = fileURLToPath(new URL("../../target/web-e2e/mixed-filament-add/", import.meta.url));
const dialog = (page: Page) => mixedDialog(page, "Add Mixed Filament");

test("a mixed filament of 1 and 2 copies slot 1, slices alternating layers, and matches OrcaSlicer", async ({
  page,
}) => {
  test.setTimeout(900_000);
  const work = fresh(artifacts, "add");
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

  await assignCube(page, 4);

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

test("an interpolated colour follows the recipe table, and the add is no undo step", async ({ page }) => {
  test.setTimeout(300_000);
  const work = fresh(artifacts, "table");
  const input = project(`${work}table.3mf`, (config) => {
    config.filament_colour = ["#F4EE2A", "#FFFFFF", "#0086D6"];
  });
  await openProject(page, input);

  // Yellow 33% + White 67%: interpolated between anchors that tie on ratio, in libstdc++ std::sort's order.
  await addMixed(page, { ratio: "33%" });
  await expect(panel(page)).toContainText("1 33% + 2 67%");
  await expect(swatch(page, 4)).toHaveCSS("background-color", rgb("#E1DE61"));
  // create_mixed_filament_from_result takes no snapshot (Plater.cpp:5042-5186): undo has nothing to go back to.
  await page.keyboard.press("Control+z");
  await page.keyboard.press("Control+y");
  await page.keyboard.press("Control+z");
  await expect(swatch(page, 4)).toHaveCSS("background-color", rgb("#E1DE61"));
  await expect(panel(page)).toContainText("1 33% + 2 67%");
  await expect(addButton(page)).toHaveCount(0);
  const config = await saveProject(page, `${work}saved.3mf`);
  expect(config.filament_mixed_components).toEqual(["", "", "", "1,2"]);
  expect(config.filament_mixed_sublayer_ratios).toEqual(["", "", "", "0.3300,0.6700"]);
});

test("the ratio clamps to 10..90 and the button needs two physical filaments", async ({ page }) => {
  test.setTimeout(240_000);
  const work = fresh(artifacts, "limits");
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

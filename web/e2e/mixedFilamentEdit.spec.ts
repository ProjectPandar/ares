// Edit Mixed Filament: a mixed row's swatch, components and menu (Plater.cpp:4549-4553, 4721-4735) open
// Sidebar::edit_mixed_filament (:5188-5343), which rewrites the slot in place and takes no undo snapshot.
import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import {
  addMixed,
  assignCube,
  changedKeys,
  chooseMixed,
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

const artifacts = fileURLToPath(new URL("../../target/web-e2e/mixed-filament-edit/", import.meta.url));
const dialog = (page: Page) => mixedDialog(page, "Edit Mixed Filament");
const components = (page: Page, text: string) => panel(page).getByRole("button", { name: text, exact: true });

/** Clicks a row entry and waits for "Edit Mixed Filament". */
async function openEdit(page: Page, entry: Locator) {
  await expect(entry).toBeVisible();
  await entry.click();
  await expect(dialog(page)).toBeVisible();
  return dialog(page);
}

async function expectRow(page: Page, text: string, tooltip: string, colour: string) {
  await expect(components(page, text)).toHaveAttribute("title", tooltip);
  await expect(swatch(page, 4)).toHaveCSS("background-color", rgb(colour));
}

test("an edited ratio rewrites the slot's ratios and colour in place and matches OrcaSlicer", async ({ page }) => {
  test.setTimeout(900_000);
  const work = fresh(artifacts, "ratio");
  await openProject(
    page,
    project(`${work}control.3mf`, () => {}),
  );
  await addMixed(page);
  await assignCube(page, 4);
  const before = await saveProject(page, `${work}before.3mf`);

  const edit = await openEdit(page, components(page, "1 50% + 2 50%"));
  await expect(edit).toContainText("1 50% + 2 50%");
  await expect(edit.getByRole("combobox", { name: "Filament 1", exact: true })).toHaveValue("1");
  await expect(edit.getByRole("combobox", { name: "Filament 2", exact: true })).toHaveValue("2");
  await expect(edit.getByRole("textbox", { name: "Filament 1 ratio", exact: true })).toHaveValue("50");
  await chooseMixed(edit, { ratio: "25" });
  // The Native GUI witness: ratio 25 on the same project gives #41E011.
  await expectRow(page, "1 25% + 2 75%", "1 (25%) + 2 (75%)", "#41E011");

  const capture = `${work}plate_1.gcode`;
  const changes = toolChanges(await slicePlate(page, capture));
  expect(new Set(changes)).toEqual(new Set([0, 1]));

  const saved = `${work}saved.3mf`;
  const after = await saveProject(page, saved);
  expect(changedKeys(before, after)).toEqual([
    "filament_colour",
    "filament_mixed_sublayer_ratios",
    "filament_multi_colour",
  ]);
  expect(after.filament_mixed_sublayer_ratios).toEqual(["", "", "", "0.2500,0.7500"]);
  expect(after.filament_colour).toEqual(["#F2754E", "#00FF00", "#96A53B", "#41E011"]);
  expect(after.filament_multi_colour).toEqual(["#F2754E", "#00FF00", "#96A53B", "#41E011"]);
  expectNative(capture, saved);
});

test("edited components keep the slot's preset and flush values", async ({ page }) => {
  test.setTimeout(300_000);
  const work = fresh(artifacts, "components");
  const input = project(`${work}matte.3mf`, (config) => {
    (config.filament_settings_id as string[])[2] = "Bambu PLA Matte @BBL X1C";
    (config.filament_density as string[])[2] = "1.32";
  });
  await openProject(page, input);
  await addMixed(page);
  const before = await saveProject(page, `${work}before.3mf`);

  const menu = panel(page).getByRole("button", { name: "Edit / Delete / Merge", exact: true });
  await expect(menu).toBeVisible();
  await menu.click();
  const edit = await openEdit(page, page.getByRole("menu").getByRole("menuitem", { name: "Edit", exact: true }));
  // A row's combo omits the other row's filament, so filament 2 moves to 3 before filament 1 takes 2.
  await chooseMixed(edit, {
    rows: [
      { row: 2, slot: 3 },
      { row: 1, slot: 2 },
    ],
    ratio: "25",
  });
  // The Native GUI witness: 2 + 3 at 25 gives #70BE2B, and slot 4 keeps Bambu PLA Basic.
  await expectRow(page, "2 25% + 3 75%", "2 (25%) + 3 (75%)", "#70BE2B");

  const after = await saveProject(page, `${work}saved.3mf`);
  expect(changedKeys(before, after)).toEqual([
    "filament_colour",
    "filament_mixed_components",
    "filament_mixed_sublayer_ratios",
    "filament_multi_colour",
  ]);
  expect(after.filament_mixed_components).toEqual(["", "", "", "2,3"]);
  expect(after.filament_mixed_sublayer_ratios).toEqual(["", "", "", "0.2500,0.7500"]);
  expect(after.filament_colour).toEqual(["#F2754E", "#00FF00", "#96A53B", "#70BE2B"]);
  expect((after.filament_settings_id as string[])[3]).toBe("Bambu PLA Basic @BBL X1C");
  expect((after.filament_density as string[])[3]).toBe("1.26");
});

test("edits follow the recipe table, reopen on the stored values, and are no undo step", async ({ page }) => {
  test.setTimeout(300_000);
  const work = fresh(artifacts, "table");
  const input = project(`${work}table.3mf`, (config) => {
    config.filament_colour = ["#F4EE2A", "#FFFFFF", "#0086D6"];
  });
  await openProject(page, input);
  await addMixed(page);

  // Cyan + Yellow 50/50: a measured entry, matched whatever the components' order.
  let edit = await openEdit(page, swatch(page, 4));
  await expect(edit).toContainText("1 50% + 2 50%");
  await chooseMixed(edit, {
    rows: [
      { row: 1, slot: 3 },
      { row: 2, slot: 1 },
    ],
  });
  await expectRow(page, "3 50% + 1 50%", "3 (50%) + 1 (50%)", "#59AA56");
  // edit_mixed_filament takes no snapshot (Plater.cpp:5188-5343): undo has nothing to go back to.
  await page.keyboard.press("Control+z");
  await expectRow(page, "3 50% + 1 50%", "3 (50%) + 1 (50%)", "#59AA56");

  // Escape, and Cancel after a typed ratio, write nothing.
  edit = await openEdit(page, components(page, "3 50% + 1 50%"));
  await expect(edit.getByRole("combobox", { name: "Filament 1", exact: true })).toHaveValue("3");
  await expect(edit.getByRole("combobox", { name: "Filament 2", exact: true })).toHaveValue("1");
  await page.keyboard.press("Escape");
  await expect(edit).toHaveCount(0);
  edit = await openEdit(page, components(page, "3 50% + 1 50%"));
  const ratio = edit.getByRole("textbox", { name: "Filament 1 ratio", exact: true });
  await ratio.fill("33");
  await ratio.press("Enter");
  await edit.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(edit).toHaveCount(0);
  await expectRow(page, "3 50% + 1 50%", "3 (50%) + 1 (50%)", "#59AA56");

  // Cyan 33% + Yellow 67%: Lab interpolation between the 30/70 and 35/65 entries.
  edit = await openEdit(page, components(page, "3 50% + 1 50%"));
  await chooseMixed(edit, { ratio: "33" });
  await expectRow(page, "3 33% + 1 67%", "3 (33%) + 1 (67%)", "#74B345");
  await page.keyboard.press("Control+z");
  await expectRow(page, "3 33% + 1 67%", "3 (33%) + 1 (67%)", "#74B345");

  // The stored ratio comes back as (int)(v * 100 + 0.5f), and OK without typing keeps it.
  edit = await openEdit(page, components(page, "3 33% + 1 67%"));
  await expect(edit).toContainText("3 33% + 1 67%");
  await expect(edit.getByRole("textbox", { name: "Filament 1 ratio", exact: true })).toHaveValue("33");
  await chooseMixed(edit, {});
  const config = await saveProject(page, `${work}saved.3mf`);
  expect(config.filament_mixed_components).toEqual(["", "", "", "3,1"]);
  expect(config.filament_mixed_sublayer_ratios).toEqual(["", "", "", "0.3300,0.6700"]);
  expect(config.filament_colour).toEqual(["#F4EE2A", "#FFFFFF", "#0086D6", "#74B345"]);
});

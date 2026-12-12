// An undo snapshot holds the model and the plates (UndoRedo::StackImpl::take_snapshot, UndoRedo.cpp:937-981), and no
// slot edit takes one: undo and redo restore the cube's filament and leave the slots as the last slot edit left them
// (Plater::priv::undo_redo_to, Plater.cpp:15415-15554). Each expectation is the OrcaSlicer 2.5.0 GUI's save after the
// same steps on the same project.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import {
  addMixed,
  assignCube,
  chooseMixed,
  fresh,
  mixedDialog,
  openProject,
  project,
  saveProject,
  slicePlate,
  swatch,
} from "./mixedFilamentProject";

const artifacts = fileURLToPath(new URL("../../target/web-e2e/undo-slot-edits/", import.meta.url));
const COLOURS = ["#0086D6", "#F4EE2A", "#96A53B"];
// The Native save's matrix after slot 1 turns #C12E1F (auto_calc_flushing_volumes, Plater.cpp:6988-7128).
const RECOLOURED_FLUSH = ["0", "419", "357", "89", "0", "280", "206", "280", "0"];

/** The X1C project with three Bambu PLA Basic in the table colours; its cube is on filament 1. */
async function open(page: Page, name: string) {
  const work = fresh(artifacts, name);
  await openProject(
    page,
    project(`${work}input.3mf`, (config) => {
      config.filament_colour = COLOURS;
    }),
  );
  return work;
}

const cubeFilament = (page: Page, slot: number) =>
  page
    .getByTestId("object-list")
    .getByRole("treeitem")
    .filter({ hasText: "cube0.stl" })
    .first()
    .getByRole("img", { name: `Filament ${slot}`, exact: true });

/** The object's and its parts' `extruder` entries in the saved model settings. */
const extruders = (path: string) =>
  [
    ...strFromU8(unzipSync(readFileSync(path))["Metadata/model_settings.config"]!).matchAll(
      /<metadata key="extruder" value="(\d+)"\/>/g,
    ),
  ].map(([, slot]) => slot);

async function recolourFirst(page: Page) {
  await swatch(page, 1).click();
  const picker = page.getByRole("dialog", { name: "Color Picker", exact: true });
  const hex = picker.getByRole("textbox", { name: "Hex color", exact: true });
  await hex.fill("C12E1F");
  await hex.press("Enter");
  await picker.getByRole("button", { name: "OK", exact: true }).click();
  await expect(picker).toHaveCount(0);
}

async function firstSlotAction(page: Page, action: "Delete" | "Merge with") {
  await page.getByRole("button", { name: "Filament 1 actions", exact: true }).click();
  await page.getByRole("menuitem", { name: action, exact: true }).click();
}

test("undo of an assignment keeps a later mixed ratio edit", async ({ page }) => {
  test.setTimeout(240_000);
  const work = await open(page, "mixed");
  await addMixed(page);
  await assignCube(page, 4);
  await expect(cubeFilament(page, 4)).toBeVisible();
  await swatch(page, 4).click();
  await chooseMixed(mixedDialog(page, "Edit Mixed Filament"), { ratio: "75" });

  await page.keyboard.press("Control+z");
  await expect(cubeFilament(page, 1)).toBeVisible();
  const config = await saveProject(page, `${work}undone.3mf`);
  expect(extruders(`${work}undone.3mf`)).toEqual(["1"]);
  expect(config.filament_mixed_components).toEqual(["", "", "", "1,2"]);
  expect(config.filament_mixed_sublayer_ratios).toEqual(["", "", "", "0.7500,0.2500"]);
  expect(config.filament_colour).toEqual([...COLOURS, "#219F72"]);
});

test("undo of an assignment keeps a later colour edit and its flushing volumes", async ({ page }) => {
  test.setTimeout(240_000);
  const work = await open(page, "colour");
  await assignCube(page, 2);
  await expect(cubeFilament(page, 2)).toBeVisible();
  await recolourFirst(page);

  await page.keyboard.press("Control+z");
  await expect(cubeFilament(page, 1)).toBeVisible();
  const config = await saveProject(page, `${work}undone.3mf`);
  expect(extruders(`${work}undone.3mf`)).toEqual(["1"]);
  expect(config.filament_colour).toEqual(["#C12E1F", ...COLOURS.slice(1)]);
  expect(config.flush_volumes_matrix).toEqual(RECOLOURED_FLUSH);
});

test("undo of an assignment keeps a later Delete and the saved extruder", async ({ page }) => {
  test.setTimeout(240_000);
  const work = await open(page, "delete");
  await assignCube(page, 3);
  await expect(cubeFilament(page, 3)).toBeVisible();
  await firstSlotAction(page, "Delete");
  await expect(swatch(page, 3)).toHaveCount(0);
  await expect(cubeFilament(page, 2)).toBeVisible();

  // The snapshot's raw extruder comes back without a remap.
  await page.keyboard.press("Control+z");
  await expect(cubeFilament(page, 1)).toBeVisible();
  await expect(swatch(page, 3)).toHaveCount(0);
  const config = await saveProject(page, `${work}undone.3mf`);
  expect(extruders(`${work}undone.3mf`)).toEqual(["1"]);
  expect(config.filament_colour).toEqual(COLOURS.slice(1));
});

test("redo after a slot edit restores the assignment and keeps the slot edit", async ({ page }) => {
  test.setTimeout(240_000);
  const work = await open(page, "redo");
  await assignCube(page, 2);
  await expect(cubeFilament(page, 2)).toBeVisible();
  await page.keyboard.press("Control+z");
  await expect(cubeFilament(page, 1)).toBeVisible();
  await recolourFirst(page);

  await page.keyboard.press("Control+y");
  await expect(cubeFilament(page, 2)).toBeVisible();
  const config = await saveProject(page, `${work}redone.3mf`);
  expect(extruders(`${work}redone.3mf`)).toEqual(["2"]);
  expect(config.filament_colour).toEqual(["#C12E1F", ...COLOURS.slice(1)]);
  expect(config.flush_volumes_matrix).toEqual(RECOLOURED_FLUSH);
});

test("undo past a Merge saves and slices the saved extruder", async ({ page }) => {
  test.setTimeout(400_000);
  const work = await open(page, "merge");
  await assignCube(page, 2);
  await expect(cubeFilament(page, 2)).toBeVisible();
  await firstSlotAction(page, "Merge with");
  await page.getByRole("menuitem", { name: /^Filament 3:/ }).click();
  await expect(swatch(page, 3)).toHaveCount(0);

  await page.keyboard.press("Control+z");
  await expect(swatch(page, 3)).toHaveCount(0);
  await expect(cubeFilament(page, 1)).toBeVisible();
  const config = await saveProject(page, `${work}undone.3mf`);
  expect(extruders(`${work}undone.3mf`)).toEqual(["1"]);
  expect(config.filament_colour).toEqual(COLOURS.slice(1));

  // The slice rebuilds the loaded project, whose cube the Merge would remap to 2: it must print the saved 1.
  const gcode = await slicePlate(page, `${work}undone.gcode`);
  const used = /^; filament used \[mm\] = (.+)$/m.exec(gcode)![1]!.split(/,\s*/).map(Number);
  expect(used).toHaveLength(2);
  expect(used[0]).toBeGreaterThan(0);
  expect(used[1]).toBe(0);
});

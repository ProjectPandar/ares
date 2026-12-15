// An undo restores the cube's `extruder` 3 after a Delete left two filaments (UndoRedo.cpp:1009-1022). Native
// slices that live state: Print::apply clips the selector to filament 1 (PrintObject.cpp:4276-4280,4394-4440)
// and still counts the raw 3 as a used filament (Print.cpp:705-726). The oracle is the source probe on the
// browser's save, with the `extruder` 3 written back after the load (tools/chain-probe/extruder-clip). The Native
// GUI save of the same steps only cross-checks the saved object extruder: its label ids are that GUI session's
// runtime ids (Model.hpp:1433-1441), and it carries keys the GUI composes on save.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { extruderClipProbeForLane, runRestoreProbe } from "./extruderClipOracle";
import { assignCube, fresh, openProject, project, saveProject, slicePlate, swatch } from "./mixedFilamentProject";
import { normalize } from "./orcaGcode";

const artifacts = fileURLToPath(new URL("../../target/web-e2e/undo-extruder-above-count/", import.meta.url));
const fixture = fileURLToPath(
  new URL("../../tests/parity/undo-extruder-above-count/x1c-cube-extruder-3-of-2.3mf", import.meta.url),
);
const COLOURS = ["#0086D6", "#F4EE2A", "#96A53B"];
const lanes = ["official", "seeded"] as const;

const extruders = (path: string) =>
  [
    ...strFromU8(unzipSync(readFileSync(path))["Metadata/model_settings.config"]!).matchAll(
      /<metadata key="extruder" value="(\d+)"\/>/g,
    ),
  ].map(([, slot]) => slot);

/** The three-colour X1C project: assign the cube to 3, then 2, delete slot 3, undo. */
async function undoPastDelete(page: Page, work: string) {
  await openProject(
    page,
    project(`${work}input.3mf`, (config) => {
      config.filament_colour = COLOURS;
    }),
  );
  await assignCube(page, 3);
  await assignCube(page, 2);
  await page.getByRole("button", { name: "Filament 3 actions", exact: true }).click();
  await page.getByRole("menuitem", { name: "Delete", exact: true }).click();
  await expect(swatch(page, 3)).toHaveCount(0);
  await page.keyboard.press("Control+z");
  await expect(swatch(page, 3)).toHaveCount(0);
}

for (const lane of lanes) {
  test(`a slice after undo past a Delete matches the ${lane} Native source probe`, async ({ page }, info) => {
    test.setTimeout(400_000);
    const probe = extruderClipProbeForLane(lane);
    test.skip(probe === null, `The ${lane} extruder-clip probe was not provisioned`);
    const work = fresh(artifacts, lane);
    await undoPastDelete(page, work);
    await saveProject(page, `${work}undone.3mf`);
    expect(extruders(`${work}undone.3mf`), "the browser save holds the Native GUI save's extruder").toEqual(
      extruders(fixture),
    );
    expect(
      JSON.parse(strFromU8(unzipSync(readFileSync(`${work}undone.3mf`))["Metadata/project_settings.config"]!)),
      "the browser save drops the empty plugins manifest like the GUI save (Config.cpp:1596-1601)",
    ).not.toHaveProperty("plugins");

    const actual = await slicePlate(page, `${work}undone.gcode`);
    const { receipt, gcode: expected } = runRestoreProbe(probe!, lane, `${work}undone.3mf`, 3, info);
    expect(receipt.filament_count).toBe(2);
    expect(receipt.loaded.map(({ extruder }) => extruder)).toEqual([1]);
    expect(receipt.sliced.map(({ extruder }) => extruder)).toEqual([3]);
    expect(normalize(actual, "Ares"), `${lane} whole G-code`).toBe(normalize(expected, "OrcaSlicer"));
  });
}

// Deleting a filament renumbers the plate tool changes once (Plater.cpp:21504-21519), and a tick added afterwards
// already holds the new numbers (Plater.cpp:8195-8215). The slice reads the model as it stands. The oracle is
// Native CLI on the browser's save in each lane: the save holds the ticks. The CLI prints the config groups the
// save does not store (OrcaSlicer.cpp:3202-3205); withoutCliGroups drops those lines, each entry of them empty.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { fresh, openProject, project, saveProject, slicePlate, swatch } from "./mixedFilamentProject";
import { normalize } from "./orcaGcode";
import { withoutCliGroups } from "./platerExport";
import { orcaPlate, orcaPlateReference } from "./platerOracle";
import { PROJECT_CONFIG } from "./presetSelectOracle";

const artifacts = fileURLToPath(new URL("../../target/web-e2e/session-tool-change-remap-once/", import.meta.url));
const fixture = (name: string) =>
  fileURLToPath(new URL(`../../tests/parity/session-tool-change-remap-once/${name}`, import.meta.url));
const COLOURS = ["#0086D6", "#F4EE2A", "#96A53B"];
const lanes = ["official", "seeded"] as const;

const slider = (page: Page) => page.getByTestId("layer-slider");
const topThumb = (page: Page) => slider(page).getByRole("slider", { name: "Top layer", exact: true });

/** The saved tool changes as [top_z, extruder]. */
const toolChanges = (path: string) =>
  [
    ...strFromU8(unzipSync(readFileSync(path))["Metadata/custom_gcode_per_layer.xml"]!).matchAll(
      /<layer top_z="([^"]+)" type="2" extruder="(\d+)"/g,
    ),
  ].map(([, z, extruder]) => [Number(z), Number(extruder)]);

async function deleteSlot2(page: Page) {
  await page.getByRole("button", { name: "Filament 2 actions", exact: true }).click();
  await page.getByRole("menuitem", { name: "Delete", exact: true }).click();
  await expect(swatch(page, 3)).toHaveCount(0);
}

/** Change Filament → Filament 2 on the layer below the top of the sliced plate; returns that layer's Z. */
async function addFilament2(page: Page) {
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page.getByTestId("toolpaths-pending")).toHaveCount(0);
  await topThumb(page).focus();
  await topThumb(page).press("End");
  await topThumb(page).press("PageDown");
  const [, layer, z] = /^Layer (\d+), ([\d.]+) mm$/.exec((await topThumb(page).getAttribute("aria-valuetext"))!)!;
  await topThumb(page).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Change Filament", exact: true }).click();
  await page.getByRole("menuitem", { name: "Filament 2", exact: true }).click();
  await expect(page.getByRole("menu")).toHaveCount(0);
  await expect(slider(page).getByRole("img", { name: `Color at layer ${layer}`, exact: true })).toBeVisible();
  return Number(z);
}

function expectNative(lane: (typeof lanes)[number], saved: string, actual: string) {
  const plater = { full_fff_config: strFromU8(unzipSync(readFileSync(saved))[PROJECT_CONFIG]!) };
  expect(normalize(actual, "Ares"), `${lane} whole G-code`).toBe(withoutCliGroups(orcaPlate(saved, 1, lane)!, plater));
}

for (const lane of lanes) {
  test(`a loaded tick renumbered by a Delete slices like ${lane} Native`, async ({ page }) => {
    test.setTimeout(400_000);
    test.skip(orcaPlateReference(lane) === null, `The ${lane} plater oracle was not provisioned`);
    const work = fresh(artifacts, `loaded-${lane}`);
    await openProject(page, fixture("x1c-cube-tool-change-to-3.3mf"));
    await deleteSlot2(page);
    await saveProject(page, `${work}deleted.3mf`);
    expect(toolChanges(`${work}deleted.3mf`), "the browser save holds the Native GUI save's tick").toEqual(
      toolChanges(fixture("x1c-cube-tool-change-after-delete-2-gui.3mf")),
    );
    expectNative(lane, `${work}deleted.3mf`, await slicePlate(page, `${work}deleted.gcode`));
  });

  test(`a tick added after a Delete slices like ${lane} Native`, async ({ page }) => {
    test.setTimeout(600_000);
    test.skip(orcaPlateReference(lane) === null, `The ${lane} plater oracle was not provisioned`);
    const work = fresh(artifacts, `added-${lane}`);
    await openProject(
      page,
      project(`${work}input.3mf`, (config) => {
        config.filament_colour = COLOURS;
      }),
    );
    await deleteSlot2(page);
    await slicePlate(page, `${work}before-tick.gcode`);
    const z = await addFilament2(page);
    const actual = await slicePlate(page, `${work}added.gcode`);
    await saveProject(page, `${work}added.3mf`);
    expect(toolChanges(`${work}added.3mf`).map(([top, extruder]) => [top!.toFixed(2), extruder])).toEqual([
      [z.toFixed(2), 2],
    ]);
    expectNative(lane, `${work}added.3mf`, actual);
  });
}

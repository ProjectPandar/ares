// ARD 0146: Ares 0.1.119 numbered the filament columns of a saved project once per slot, which OrcaSlicer refuses.
// Opened, every slot has its own filament's values again: the G-code and the saved project match Native's.
import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { openProject, saveProject, slicePlate } from "./mixedFilamentProject";
import { expectNative } from "./presetDraftNative";

const root = fileURLToPath(new URL("../../", import.meta.url));

for (const [name, slots, columns] of [
  ["four-x1c", 4, 2],
  ["four-h2d", 4, 3],
  ["one-x1c", 1, 2],
] as const) {
  test(`${name}.3mf opens with the values of its own filaments`, async ({ page }) => {
    test.setTimeout(600_000);
    const work = `${root}target/web-e2e/damaged-filament-index/${name}/`;
    mkdirSync(work, { recursive: true });
    await openProject(page, `${root}tests/parity/damaged-self-index/${name}.3mf`);
    const dialog = page.getByRole("dialog", {
      name: /The configuration file .* was loaded, but some values were not recognized\./,
    });
    await expect(dialog).toBeVisible();
    await expect(dialog).toContainText("filament_self_index");
    await dialog.getByRole("button", { name: "OK", exact: true }).click();
    await expect(dialog).toHaveCount(0);
    if (slots > 1) {
      await page.getByRole("button", { name: "Edit filament for cube10.stl", exact: true }).click();
      await page.getByRole("menuitemradio", { name: `Filament ${slots}`, exact: true }).click();
    }
    const capture = `${work}plate_1.gcode`;
    await slicePlate(page, capture);
    const saved = `${work}saved.3mf`;
    const config = await saveProject(page, saved);
    expect(config.filament_self_index).toEqual(
      Array.from({ length: slots * columns }, (_, column) => `${Math.floor(column / columns) + 1}`),
    );
    await expectNative(capture, saved, work);
  });
}

// Color Painting's "Remap filaments" (GLGizmoMmuSegmentation.cpp): the selected object's used filaments
// (update_used_filaments, :978-1004), the remap table and its "To:" popup (render_filament_remap_ui,
// :1006-1096), and Remap (remap_filament_assignments, :1097-1184).
import { readFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import {
  action,
  expectNativeSlice,
  fresh as freshIn,
  openPainted,
  openRemap,
  PAINTED,
  panel,
  remapNode,
  saveProject,
  sliceAndExport,
  status,
  triangles,
  usedFilaments,
} from "./colourPaintingProject";
import { test } from "./failureDiagnostics";
const swatch = (page: Page, filament: number) =>
  remapNode(page).getByRole("button", { name: `Filament ${filament}`, exact: true });
const popup = (page: Page) => panel(page).getByRole("group", { name: "To:", exact: true });
const remap = (page: Page) => remapNode(page).getByRole("button", { name: "Remap", exact: true });
const reset = (page: Page) => remapNode(page).getByRole("button", { name: "Reset", exact: true });

const fresh = (name: string) => freshIn("colour-painting", name);

/** Sets `from`'s target in its "To:" popup, which lists every filament and closes on a pick. */
async function target(page: Page, from: number, to: number, filaments: number) {
  await swatch(page, from).click();
  await expect(popup(page).getByRole("button")).toHaveCount(filaments);
  await popup(page)
    .getByRole("button", { name: `Filament ${to}`, exact: true })
    .click();
  await expect(popup(page)).toHaveCount(0);
}

/** The object and part `extruder` values the project's model settings hold. */
function extruders(project: string) {
  const settings = strFromU8(unzipSync(readFileSync(project))["Metadata/model_settings.config"]);
  return [...settings.matchAll(/<metadata key="extruder" value="([^"]*)"\/>/g)].map(([, value]) => value);
}

/**
 * `paint_color` with each painted state remapped as `TriangleSelector::remap_triangle_state` re-serializes it.
 * Nibbles are read from the code's end: a node is its split count (low 2 bits) and its special side or state
 * (high 2 bits); a state of 3 or more is 0b11 then a nibble of the state minus 3 (TriangleSelector.cpp:1855-1870).
 */
function remapPaintColor(code: string, remapState: (state: number) => number) {
  const nibbles = [...code].toReversed().map((digit) => Number.parseInt(digit, 16));
  const out: number[] = [];
  let cursor = 0;
  const node = () => {
    const nibble = nibbles[cursor++];
    const split = nibble & 0b11;
    if (split > 0) {
      out.push(nibble);
      for (let child = 0; child <= split; child++) node();
      return;
    }
    let state = nibble >> 2;
    if (state === 3) state = 3 + nibbles[cursor++];
    const mapped = remapState(state);
    if (mapped < 3) out.push(mapped << 2);
    else out.push(0b1100, mapped - 3);
  };
  node();
  expect(cursor, `nibbles of ${code}`).toBe(nibbles.length);
  return out
    .toReversed()
    .map((nibble) => nibble.toString(16).toUpperCase())
    .join("");
}

/** The fixture's triangles with filament 2 painted as filament 3. */
const remappedTriangles = () =>
  triangles(PAINTED).map((triangle) =>
    triangle.replace(
      /paint_color="([0-9A-F]+)"/,
      (_, code: string) => `paint_color="${remapPaintColor(code, (state) => (state === 2 ? 3 : state))}"`,
    ),
  );

test("an opened painted object lists its filaments, saves its paint and slices like OrcaSlicer", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("read");
  await openPainted(page);
  await openRemap(page);
  // Both parts are on filament 1 and paint filaments 1 and 2.
  expect(await usedFilaments(page)).toEqual([1, 2]);
  await expect(remap(page)).toBeDisabled();
  await expect(reset(page)).toHaveCount(0);

  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  expect(triangles(saved)).toEqual(triangles(PAINTED));
  const capture = `${work}browser.gcode`;
  await sliceAndExport(page, capture);
  expectNativeSlice(capture, saved);
});

test("Remap moves filament 2's paint to filament 3, saves and slices like OrcaSlicer", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("remap");
  await openPainted(page);
  await page.getByRole("button", { name: "Add one filament", exact: true }).click();
  await openRemap(page);
  expect(await usedFilaments(page)).toEqual([1, 2]);

  await target(page, 2, 3, 3);
  // A swatch with another target shows "n >> m" (:1054-1055); Reset shows with a mapping (:492-498).
  await expect(swatch(page, 2)).toHaveAttribute("title", "2 >> 3");
  await expect(reset(page)).toBeVisible();
  await remap(page).click();
  // The table is the identity again after Remap (:485-489), and the row is refreshed (:1181).
  await expect.poll(() => usedFilaments(page)).toEqual([1, 3]);
  await expect(remap(page)).toBeDisabled();
  await expect(reset(page)).toHaveCount(0);

  const saved = `${work}saved.3mf`;
  await saveProject(page, saved);
  // The Native GUI save of this remap writes these codes and leaves both extruders at 1.
  expect(triangles(saved)).toEqual(remappedTriangles());
  expect(extruders(saved)).toEqual(["1", "1"]);
  const capture = `${work}browser.gcode`;
  await sliceAndExport(page, capture);
  expectNativeSlice(capture, saved);
});

test("undo restores the paint a remap changed, and redo remaps it again", async ({ page }) => {
  test.setTimeout(240_000);
  const work = fresh("undo");
  await openPainted(page);
  await page.getByRole("button", { name: "Add one filament", exact: true }).click();
  await openRemap(page);
  await target(page, 2, 3, 3);
  await remap(page).click();
  await expect.poll(() => usedFilaments(page)).toEqual([1, 3]);

  // Remap takes one snapshot (:1124-1126): one undo returns to the three-filament project before it.
  await page.keyboard.press("Control+z");
  await expect.poll(() => usedFilaments(page)).toEqual([1, 2]);
  const undone = `${work}undone.3mf`;
  await saveProject(page, undone);
  expect(triangles(undone)).toEqual(triangles(PAINTED));

  await page.keyboard.press("Control+Shift+z");
  await expect.poll(() => usedFilaments(page)).toEqual([1, 3]);
  const redone = `${work}redone.3mf`;
  await saveProject(page, redone);
  expect(triangles(redone)).toEqual(remappedTriangles());
});

test("an identity table cannot be applied and keeps the slice and the undo stack", async ({ page }) => {
  test.setTimeout(400_000);
  await openPainted(page);
  await action(page, "Slice plate").click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 240_000 });
  await page.getByRole("link", { name: "Prepare" }).click();
  await openRemap(page);

  // Picking a filament's own target keeps the identity: Remap stays disabled (:473-484).
  await target(page, 2, 2, 2);
  await expect(swatch(page, 2)).not.toHaveAttribute("title");
  await expect(remap(page)).toBeDisabled();
  await expect(reset(page)).toHaveCount(0);

  // Reset returns a mapping to the identity without applying it (:492-498).
  await target(page, 2, 1, 2);
  await expect(remap(page)).toBeEnabled();
  await reset(page).click();
  await expect(swatch(page, 2)).not.toHaveAttribute("title");
  await expect(remap(page)).toBeDisabled();

  await expect(status(page)).toContainText("Slice complete");
  // No snapshot was taken: undo has nothing to restore.
  await page.keyboard.press("Control+z");
  expect(await usedFilaments(page)).toEqual([1, 2]);
  await expect(status(page)).toContainText("Slice complete");
});

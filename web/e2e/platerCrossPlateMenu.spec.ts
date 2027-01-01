import { mkdirSync, rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/plater-cross-plate-menu/", import.meta.url));
/** Two cut-prism objects, object 0 on plate 1 and object 1 on plate 2. */
const FIXTURE = "tests/parity/planar-cut/align-cross-plate-second-plate.3mf";

type Probe = {
  objects: { instances: { matrix: number[] }[] }[];
  plates: number[][][];
};

/** Instance translations (column-major matrix elements 12..14) per object. */
const translations = async (page: Page) => {
  const probe = JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!) as Probe;
  return probe.objects.map(({ instances }) => instances.map(({ matrix }) => [matrix[12], matrix[13], matrix[14]]));
};

const plateMembership = async (page: Page) => {
  const probe = JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!) as Probe;
  return probe.plates;
};

async function loadFixture(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${FIXTURE}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

/** Select both objects in the object list (plain click, then Ctrl-click), then right-click the first. */
async function selectBothAndOpenMenu(page: Page) {
  const rows = page.getByTestId("object-list").getByRole("treeitem");
  // Plate 1 row, object 0, Plate 2 row, object 1.
  const first = rows.nth(1);
  const second = rows.nth(3);
  await first.click();
  await expect(first).toHaveAttribute("aria-selected", "true");
  await page.keyboard.down("Control");
  await second.click();
  await page.keyboard.up("Control");
  await expect(second).toHaveAttribute("aria-selected", "true");
  await first.click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu).toBeVisible();
  return menu;
}

test.beforeEach(async () => {
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
});

// The multi-object menu's Align front over a selection spanning two plates
// (GLGizmoAlignment.cpp:719-764: the same-plate check sits only in the
// align_parent branch): object 1 moves to object 0's front and stays on
// plate 2.
test("Align front through the object menu moves the plate-2 object across plates", async ({ page }) => {
  test.setTimeout(180_000);
  await loadFixture(page);
  expect(await translations(page)).toEqual([[[80, 50, 6]], [[524, 80, 6]]]);
  expect(await plateMembership(page)).toEqual([[[0, 0]], [[1, 0]]]);

  const menu = await selectBothAndOpenMenu(page);
  await menu.getByRole("menuitem", { name: "Align/Distribute", exact: true }).click();
  await page
    .getByRole("menu", { name: "Align/Distribute", exact: true })
    .getByRole("menuitem", { name: "Align front", exact: true })
    .click();
  await expect(menu).toHaveCount(0);
  await expect.poll(async () => translations(page), { timeout: 30_000 }).toEqual([[[80, 50, 6]], [[524, 50, 6]]]);
  expect(await plateMembership(page)).toEqual([[[0, 0]], [[1, 0]]]);
  await page.screenshot({ path: `${artifacts}align-front.png` });
});

// The multi-object menu's Center over the same cross-plate selection
// (Selection.cpp:539-552: the displacement targets the selected — current —
// plate with no same-plate check): both objects shift by the one shared
// displacement to plate 1's centre. Object 0 leaves plate 1 and object 1 stays
// on plate 2 (PartPlate.cpp:7281-7291).
test("Center through the object menu centers a cross-plate selection on the current plate", async ({ page }) => {
  test.setTimeout(180_000);
  await loadFixture(page);
  expect(await translations(page)).toEqual([[[80, 50, 6]], [[524, 80, 6]]]);
  expect(await plateMembership(page)).toEqual([[[0, 0]], [[1, 0]]]);

  const menu = await selectBothAndOpenMenu(page);
  await menu.getByRole("menuitem", { name: "Center", exact: true }).click();
  await expect(menu).toHaveCount(0);
  await expect
    .poll(async () => translations(page), { timeout: 30_000 })
    .toEqual([[[-86.5, 121, 6]], [[357.5, 151, 6]]]);
  expect(await plateMembership(page)).toEqual([[], [[1, 0]]]);
  await page.screenshot({ path: `${artifacts}center.png` });
});

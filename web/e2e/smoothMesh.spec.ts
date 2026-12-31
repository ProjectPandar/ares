// Subdivision mesh (Lost color) in the object/part menu
// (`GUI_Factories.cpp:2410-2416`, `GUI_ObjectList.cpp:6608-6705`, `TriangleMeshDeal.cpp`).
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strToU8, unzipSync, zipSync } from "fflate";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const PAINTED = "tests/parity/painted-beam/painted-split-beam-on.3mf";
const OPEN = "tests/parity/fix-model/damaged-open.3mf";
const CUT = "tests/parity/export-stl-saved-project/saved-cut.3mf";
const NEGATIVE = "tests/parity/saved-nonordinary-volumes/negative.3mf";
const ctrl = "ControlOrMeta";
const objectList = (page: Page) => page.getByTestId("object-list");

async function load(page: Page, fixture: string) {
  await openApp(page);
  await importAppFixture(page, fixture.split("/").pop()!, new Uint8Array(readFileSync(`${repositoryRoot}${fixture}`)));
}

/** negative.3mf with base-box replaced by two closed tetrahedra sharing one vertex (a non-manifold vertex). */
function brokenPartsProject() {
  const entries = unzipSync(readFileSync(`${repositoryRoot}${NEGATIVE}`));
  entries["3D/Objects/base-box.stl_1.model"] = strToU8(`<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
 <resources><object id="1" type="model"><mesh>
  <vertices>
   <vertex x="10" y="10" z="10"/>
   <vertex x="20" y="10" z="10"/><vertex x="10" y="20" z="10"/><vertex x="10" y="10" z="20"/>
   <vertex x="0" y="10" z="10"/><vertex x="10" y="0" z="10"/><vertex x="10" y="10" z="0"/>
  </vertices>
  <triangles>
   <triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="1" v3="3"/><triangle v1="0" v2="3" v3="2"/><triangle v1="1" v2="2" v3="3"/>
   <triangle v1="0" v2="5" v3="4"/><triangle v1="0" v2="4" v3="6"/><triangle v1="0" v2="6" v3="5"/><triangle v1="4" v2="5" v3="6"/>
  </triangles>
 </mesh></object></resources><build/></model>`);
  return Buffer.from(zipSync(entries));
}

function partCounts(scene: Awaited<ReturnType<typeof uiProbe>>) {
  return scene.objects[0].volumes
    .filter(({ type }) => type === "ModelPart")
    .map(({ id, indexCount }) => [id, indexCount] as const);
}

test("Subdivision mesh subdivides the object, clears painting, undoes one step and only changes a selected part", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await load(page, PAINTED);
  const before = await uiProbe(page);
  const initial = partCounts(before);
  expect(initial.length).toBeGreaterThanOrEqual(2);
  expect(before.objects[0].painted.color).toBe(true);

  const objectRow = objectList(page).locator(".object-row[data-object-id]").first();
  await objectRow.click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  const names = await menu.getByRole("menuitem").allInnerTexts();
  const smoothIndex = names.findIndex((name) => name.trim() === "Subdivision mesh (Lost color)");
  expect(smoothIndex).toBeGreaterThan(names.findIndex((name) => name.trim() === "Simplify Model"));
  expect(smoothIndex).toBeLessThan(names.findIndex((name) => name.trim() === "Fix Model"));
  const smooth = menu.getByRole("menuitem", { name: "Subdivision mesh (Lost color)", exact: true });
  await expect(smooth).toBeEnabled();
  await smooth.click();
  await expect.poll(async () => partCounts(await uiProbe(page))).toEqual(initial.map(([id, count]) => [id, count * 4]));
  await expect.poll(async () => (await uiProbe(page)).objects[0].painted.color).toBe(false);

  await page.keyboard.press(`${ctrl}+z`);
  await expect.poll(async () => partCounts(await uiProbe(page))).toEqual(initial);
  await expect.poll(async () => (await uiProbe(page)).objects[0].painted.color).toBe(true);
  await page.keyboard.press(`${ctrl}+y`);
  await expect.poll(async () => partCounts(await uiProbe(page))).toEqual(initial.map(([id, count]) => [id, count * 4]));

  await page.keyboard.press(`${ctrl}+z`);
  await expect.poll(async () => partCounts(await uiProbe(page))).toEqual(initial);
  const toggle = objectList(page).getByRole("button", { name: "Toggle parts" }).first();
  if ((await objectList(page).locator(".object-row.object-part").count()) === 0) await toggle.click();
  const part = objectList(page).locator(".object-row.object-part").first();
  await part.click({ button: "right" });
  const partMenu = page.getByRole("menu", { name: "Object menu" });
  const partSmooth = partMenu.getByRole("menuitem", { name: "Subdivision mesh (Lost color)", exact: true });
  await expect(partSmooth).toBeEnabled();
  await partSmooth.click();
  await expect
    .poll(async () => {
      const counts = partCounts(await uiProbe(page));
      return counts.filter(([, count], index) => count !== initial[index][1]).length;
    })
    .toBe(1);
  expect((await uiProbe(page)).objects[0].painted.color).toBe(true);
});

test("Subdivision mesh is disabled for an open mesh and keeps cut information", async ({ page }) => {
  test.setTimeout(300_000);
  await load(page, OPEN);
  await objectList(page).locator(".object-row[data-object-id]").first().click({ button: "right" });
  let menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu.getByRole("menuitem", { name: "Subdivision mesh (Lost color)", exact: true })).toBeDisabled();

  await load(page, CUT);
  const before = partCounts(await uiProbe(page));
  expect((await uiProbe(page)).objects[0].isCut).toBe(true);
  await objectList(page).locator(".object-row[data-object-id]").first().click({ button: "right" });
  menu = page.getByRole("menu", { name: "Object menu" });
  const smooth = menu.getByRole("menuitem", { name: "Subdivision mesh (Lost color)", exact: true });
  await expect(smooth).toBeEnabled();
  await smooth.click();
  await expect.poll(async () => partCounts(await uiProbe(page))).toEqual(before.map(([id, count]) => [id, count * 4]));
  expect((await uiProbe(page)).objects[0].isCut).toBe(true);
});

test("Subdivision mesh keeps the good parts and shows the broken part notice", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "broken-parts.3mf", brokenPartsProject());
  const before = partCounts(await uiProbe(page));
  expect(before.map(([, count]) => count / 3)).toEqual([8, 12]);
  await objectList(page).locator(".object-row[data-object-id]").first().click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  const smooth = menu.getByRole("menuitem", { name: "Subdivision mesh (Lost color)", exact: true });
  await expect(smooth).toBeEnabled();
  await smooth.click();
  const notice = page.getByRole("dialog", { name: "OrcaSlicer warning" });
  await expect(notice).toContainText('"base-box.stl" part\'s mesh contains errors. Please repair it first.');
  await notice.getByRole("button", { name: "OK", exact: true }).click();
  await expect(notice).toHaveCount(0);
  await expect.poll(async () => partCounts(await uiProbe(page))).toEqual([before[0], [before[1][0], before[1][1] * 4]]);
  await page.keyboard.press(`${ctrl}+z`);
  await expect.poll(async () => partCounts(await uiProbe(page))).toEqual(before);
});

// Subdivision mesh (Lost color) in the object/part menu
// (`GUI_Factories.cpp:2410-2416`, `GUI_ObjectList.cpp:6608-6705`, `TriangleMeshDeal.cpp`).
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strToU8, unzipSync, zipSync } from "fflate";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import {
  callOracle,
  importAppFixture,
  loadOracle,
  openApp,
  openOracle,
  oracleScene,
  startOracleServer,
  uiProbe,
} from "./platerOpsOracle";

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
   <vertex x="10" y="10" z="10"/><vertex x="20" y="10" z="10"/><vertex x="10" y="20" z="10"/>
   <vertex x="10" y="10" z="20"/><vertex x="20" y="20" z="20"/><vertex x="10" y="20" z="20"/><vertex x="20" y="20" z="10"/>
  </vertices>
  <triangles>
   <triangle v1="0" v2="2" v3="3"/><triangle v1="4" v2="5" v3="6"/>
   <triangle v1="4" v2="6" v3="5"/><triangle v1="0" v2="4" v3="5"/>
  </triangles>
 </mesh></object></resources><build/></model>`);
  return Buffer.from(zipSync(entries));
}

/** A closed UV sphere binary STL with more than 250,000 triangles (over one million after subdivision). */
function largeSphereStl() {
  const slices = 320;
  const stacks = 400;
  const radius = 5;
  const triangles = 2 * slices * (stacks - 1);
  const bytes = Buffer.alloc(84 + triangles * 50);
  bytes.write("large-sphere", 0);
  bytes.writeUInt32LE(triangles, 80);
  const point = (stack: number, slice: number): [number, number, number] => {
    const phi = (Math.PI * stack) / stacks;
    const theta = (2 * Math.PI * slice) / slices;
    return [radius * Math.sin(phi) * Math.cos(theta), radius * Math.sin(phi) * Math.sin(theta), radius * Math.cos(phi)];
  };
  let offset = 84;
  const triangle = (a: [number, number, number], b: [number, number, number], c: [number, number, number]) => {
    const u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    const v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    const normal = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    for (const value of [...normal, ...a, ...b, ...c]) {
      bytes.writeFloatLE(value, offset);
      offset += 4;
    }
    bytes.writeUInt16LE(0, offset);
    offset += 2;
  };
  const north = point(0, 0);
  const south = point(stacks, 0);
  for (let slice = 0; slice < slices; slice++) {
    const next = (slice + 1) % slices;
    triangle(north, point(1, slice), point(1, next));
    for (let stack = 1; stack < stacks - 1; stack++) {
      const a = point(stack, slice);
      const b = point(stack + 1, slice);
      const c = point(stack + 1, next);
      const d = point(stack, next);
      triangle(a, b, d);
      triangle(b, c, d);
    }
    triangle(south, point(stacks - 1, next), point(stacks - 1, slice));
  }
  expect(offset).toBe(bytes.length);
  return bytes;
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
  await menu.getByRole("menuitem", { name: "Modify", exact: true }).click();
  const modify = page.getByRole("menu", { name: "Modify", exact: true });
  const names = await modify.getByRole("menuitem").allInnerTexts();
  const smoothIndex = names.findIndex((name) => name.trim() === "Subdivision mesh (Lost color)");
  expect(smoothIndex).toBeGreaterThan(names.findIndex((name) => name.trim() === "Simplify Model"));
  expect(smoothIndex).toBeLessThan(names.findIndex((name) => name.trim() === "Fix Model"));
  const smooth = modify.getByRole("menuitem", { name: "Subdivision mesh (Lost color)", exact: true });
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
  await partMenu.getByRole("menuitem", { name: "Modify", exact: true }).click();
  const partSmooth = page
    .getByRole("menu", { name: "Modify", exact: true })
    .getByRole("menuitem", { name: "Subdivision mesh (Lost color)", exact: true });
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
  await menu.getByRole("menuitem", { name: "Modify", exact: true }).click();
  await expect(
    page
      .getByRole("menu", { name: "Modify", exact: true })
      .getByRole("menuitem", { name: "Subdivision mesh (Lost color)", exact: true }),
  ).toBeDisabled();

  await load(page, CUT);
  const before = partCounts(await uiProbe(page));
  expect((await uiProbe(page)).objects[0].isCut).toBe(true);
  await objectList(page).locator(".object-row[data-object-id]").first().click({ button: "right" });
  menu = page.getByRole("menu", { name: "Object menu" });
  await menu.getByRole("menuitem", { name: "Modify", exact: true }).click();
  const smooth = page
    .getByRole("menu", { name: "Modify", exact: true })
    .getByRole("menuitem", { name: "Subdivision mesh (Lost color)", exact: true });
  await expect(smooth).toBeEnabled();
  await smooth.click();
  await expect.poll(async () => partCounts(await uiProbe(page))).toEqual(before.map(([id, count]) => [id, count * 4]));
  expect((await uiProbe(page)).objects[0].isCut).toBe(true);
});

test("Subdivision mesh keeps the good parts and returns the broken part notice", async ({ page }) => {
  test.setTimeout(180_000);
  const { server, url } = await startOracleServer(`${test.info().project.outputDir}/smooth-mesh-page`);
  try {
    await openOracle(page, url);
    await loadOracle(page, "broken-parts.3mf", brokenPartsProject());
    const objectId = (await oracleScene(page)).objects[0].id;
    const result = (await callOracle(page, "smoothMesh", objectId, null, false)) as {
      layout: unknown;
      notice: string | null;
    };
    expect(result.notice).toBe('"base-box.stl" part\'s mesh contains errors. Please repair it first.');
    const volumes = (await oracleScene(page)).objects[0].volumes;
    expect(volumes.find(({ name }) => name === "base-box.stl")?.indexCount).toBe(12);
    expect(volumes.find(({ name }) => name === "overlay-box.stl")?.indexCount).toBe(48 * 3);
  } finally {
    await server.close();
  }
});

test("Subdivision mesh asks above one million faces and No changes nothing", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "large-sphere.stl", largeSphereStl());
  const before = await uiProbe(page);
  const name = before.objects[0].name;
  await objectList(page).locator(".object-row[data-object-id]").first().click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await menu.getByRole("menuitem", { name: "Modify", exact: true }).click();
  await page
    .getByRole("menu", { name: "Modify", exact: true })
    .getByRole("menuitem", { name: "Subdivision mesh (Lost color)", exact: true })
    .click();
  const dialog = page.getByRole("dialog", { name: "OrcaSlicer warning" });
  await expect(dialog).toContainText(
    `Object "${name}" will exceed 1 million faces after this subdivision, which may increase slicing time. Do you want to continue?`,
  );
  await dialog.getByRole("button", { name: "No", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(await uiProbe(page)).toEqual(before);
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(async () => (await uiProbe(page)).objects.length).toBe(0);
});

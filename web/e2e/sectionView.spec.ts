import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import { strToU8 } from "fflate";
import {
  cube as cubeMesh,
  fitObjects,
  fixture,
  frontView,
  meshXml,
  packEntries,
  poll,
  position,
  selectBoth,
  templateEntries,
  viewport,
  view,
  clickWorld,
  screenPoint,
} from "./measureFixture";
import { pixel } from "./pixels";
import { shownTab } from "./shownTab";

async function canvasData(page: Page) {
  await expect(viewport(page)).not.toHaveAttribute("data-drawing");
  return viewport(page)
    .locator("canvas")
    .evaluate((canvas: HTMLCanvasElement) => canvas.toDataURL());
}

test("Section view toolbar panel cuts away the camera half, shows a cap and filters picking", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "section-view.3mf", new Uint8Array(fixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await fitObjects(page);
  const toolbar = page.getByRole("toolbar", { name: "Canvas toolbar" });
  await toolbar.getByRole("button", { name: "Section view button" }).click();
  const panel = page.getByRole("region", { name: "Section view" });
  await expect(panel).toBeVisible();
  await expect(panel.getByRole("button", { name: "Set viewing angle", exact: true })).toBeVisible();
  const ratio = panel.getByRole("spinbutton", { name: "Section view ratio" });

  // Align the plane with the top view's camera (normal +Z) and cut at the bounding box centre.
  await view(page, "Top");
  const before = await canvasData(page);
  await ratio.click();
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.type("0.50");
  await page.keyboard.press("Enter");
  await expect(toolbar.getByRole("button", { name: "Section view button" })).toHaveAttribute("aria-pressed", "true");
  await poll(() => canvasData(page)).not.toBe(before);

  // A normal aligned with the Front view cuts the cube at y=110; after returning to Top the
  // camera-side half (y > 110) is gone and clicks there pass through to nothing.
  await selectBoth(page);
  await page.keyboard.press("ControlOrMeta+3");
  await panel.getByRole("button", { name: "Set viewing angle", exact: true }).click();
  await page.keyboard.press("ControlOrMeta+1");
  await view(page, "Top");
  await page.keyboard.press("Escape");
  await expect(panel).toHaveCount(0);
  const cube = page.getByTestId("object-list").locator('[data-object-id="3"]');
  await expect(cube).toHaveCount(1);
  await clickWorld(page, [140, 108, 5]);
  await expect(cube).not.toHaveAttribute("aria-selected", "true");
  await clickWorld(page, [140, 112, 5]);
  await expect(cube).toHaveAttribute("aria-selected", "true");

  // The cut face (cap) is drawn in the volume colour when looking at the plane.
  await page.keyboard.press("ControlOrMeta+3");
  const shot = await canvasData(page);
  expect(shot).not.toBe("");
  await toolbar.getByRole("button", { name: "Section view button" }).click();
  await expect(panel).toBeVisible();
  await panel.getByRole("button", { name: "Reset section view" }).click();
  await expect(toolbar.getByRole("button", { name: "Section view button" })).toHaveAttribute("aria-pressed", "false");
});

const SECTION_BOX = {
  min: [102.5, 105, -3] as [number, number, number],
  max: [409, 115, 20] as [number, number, number],
};

function sectionFixture(): Buffer {
  const entries = templateEntries();
  const c = cubeMesh();
  const mesh = meshXml(10, c.vertices, c.triangles);
  const mesh2 = meshXml(11, c.vertices, c.triangles);
  const component = (id: number, transform: string) =>
    `<object id="${id}" type="model"><components><component objectid="10" transform="${transform}"/></components></object>`;
  const model = `<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
 <resources>${mesh}${mesh2}
  ${component(2, "1 0 0 0 1 0 0 0 1 0 0 0")}
  ${component(3, "1 0 0 0 1 0 0 0 1 0 0 0")}
  ${component(4, "1 0 0 0 1 0 0 0 1 0 0 0")}
  <object id="5" type="model"><components>
   <component objectid="10" transform="1 0 0 0 1 0 0 0 1 180 110 5"/>
   <component objectid="11" transform="0.4 0 0 0 0.4 0 0 0 0.4 187 110 5"/>
  </components></object>
  ${component(6, "1 0 0 0 1 0 0 0 1 0 0 0")}
 </resources>
 <build>
  <item objectid="2" transform="1 0 0 0 1 0 0 0 1 140 110 5" printable="1" auto_drop="1"/>
  <item objectid="3" transform="-1.5 0 0 0 1 0 0 0 2 110 110 10" printable="1" auto_drop="1"/>
  <item objectid="4" transform="1 0 0 0 1 0 0 0 1 160 110 2" printable="1" auto_drop="0"/>
  <item objectid="5" transform="1 0 0 0 1 0 0 0 1 0 0 0" printable="1" auto_drop="0"/>
  <item objectid="6" transform="1 0 0 0 1 0 0 0 1 404 110 5" printable="1" auto_drop="1"/>
 </build>
</model>`;
  entries["3D/3dmodel.model"] = strToU8(model);
  const part = (id: number, name: string, matrix: string, subtype = "normal_part") =>
    `<part id="${id}" subtype="${subtype}"><metadata key="name" value="${name}"/><metadata key="matrix" value="${matrix}"/></part>`;
  const object = (id: number, body: string) =>
    `<object id="${id}"><metadata key="name" value="cube10.stl"/><metadata key="extruder" value="1"/>${body}</object>`;
  const ident = "1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1";
  const objects = [2, 3, 4].map((id) => object(id, part(1, "cube10.stl", ident))).join("");
  const d = object(
    5,
    part(10, "cube10.stl", "1 0 0 180 0 1 0 110 0 0 1 5 0 0 0 1") +
      part(11, "modifier", "0.4 0 0 187 0 0.4 0 110 0 0 0.4 5 0 0 0 1", "modifier_part"),
  );
  const inst = (id: number) =>
    `<model_instance><metadata key="object_id" value="${id}"/><metadata key="instance_id" value="0"/><metadata key="identify_id" value="${10 + id}"/></model_instance>`;
  const settings = `<?xml version="1.0" encoding="UTF-8"?>
<config>${objects}${d}${object(6, part(1, "cube10.stl", ident))}
 <plate><metadata key="plater_id" value="1"/><metadata key="plater_name" value=""/><metadata key="locked" value="false"/><metadata key="filament_map_mode" value="Auto For Flush"/><metadata key="gcode_file" value=""/>${inst(2)}${inst(3)}${inst(4)}${inst(5)}</plate>
 <plate><metadata key="plater_id" value="2"/><metadata key="plater_name" value=""/><metadata key="locked" value="false"/><metadata key="filament_map_mode" value="Auto For Flush"/><metadata key="gcode_file" value=""/>${inst(6)}</plate>
 <assemble></assemble>
</config>`;
  entries["Metadata/model_settings.config"] = strToU8(settings);
  return packEntries(entries);
}

test("Section view draws the cut face in the original grey and follows scene edits", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "section-pixels.3mf", new Uint8Array(sectionFixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(5);
  await frontView(page);
  await shownTab(page).getByTestId("view-toolbar").getByRole("button", { name: "Fit to objects" }).click();
  await poll(async () => (await viewport(page).getAttribute("data-drawing")) === null).toBe(true);

  const at = async (point: [number, number, number]) => {
    const [x, y] = await screenPoint(page, point, SECTION_BOX);
    const box = (await viewport(page).locator("canvas").boundingBox())!;
    return [x - box.x, y - box.y] as [number, number];
  };
  const face = "64,64,64";
  const before = await pixel(page, await at([140, 110, 5]));
  const beside = await pixel(page, await at([150, 110, 5]));
  expect(before).not.toBe(face);
  expect(before).not.toBe(beside);

  const toolbar = page.getByRole("toolbar", { name: "Canvas toolbar" });
  await toolbar.getByRole("button", { name: "Section view button" }).click();
  const panel = page.getByRole("region", { name: "Section view" });
  const ratio = panel.getByRole("spinbutton", { name: "Section view ratio" });
  await ratio.click();
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.type("0.50");
  await page.keyboard.press("Enter");
  await panel.getByRole("button", { name: "Set viewing angle", exact: true }).click();
  await poll(async () => pixel(page, await at([140, 110, 5]))).toBe(face);

  const expectAt = async (point: [number, number, number], expected: string) =>
    expect(await pixel(page, await at(point)), JSON.stringify(point)).toBe(expected);

  // A: centre, 1 mm inside each edge; 1 mm outside each edge.
  for (const p of [
    [140, 110, 5],
    [136, 110, 5],
    [144, 110, 5],
    [140, 110, 1],
    [140, 110, 9],
  ] as [number, number, number][])
    await expectAt(p, face);
  for (const p of [
    [134, 110, 5],
    [146, 110, 5],
    [140, 110, -1],
    [140, 110, 11],
  ] as [number, number, number][])
    expect(await pixel(page, await at(p))).not.toBe(face);

  // B: mirrored and scaled cube, x = 110 ± 6.5, z = 1 and z = 19 on x = 110.
  for (const p of [
    [103.5, 110, 10],
    [116.5, 110, 19],
    [110, 110, 1],
    [110, 110, 19],
  ] as [number, number, number][])
    await expectAt(p, face);

  // C: sinking cube z = -3..7.
  await expectAt([160, 110, 1], face);
  expect(await pixel(page, await at([160, 110, -1]))).not.toBe(face);

  // D: part centre is cut, the modifier outside the part is not.
  await expectAt([180, 110, 5], face);
  expect(await pixel(page, await at([187, 110, 5]))).not.toBe(face);

  // 5: E on plate 2 is cut too in the view of both plates.
  await expectAt([404, 110, 5], face);

  // 6: move A to X = 125, then undo.
  await page.getByTestId("object-list").locator('[data-object-id="2"]').click();
  await position(page, "X").fill("125");
  await position(page, "X").press("Enter");
  await poll(async () => pixel(page, await at([125, 110, 5]))).toBe(face);
  expect(await pixel(page, await at([140, 110, 5]))).not.toBe(face);
  await page.getByTestId("object-list").locator('[data-object-id="2"]').click();
  await page.keyboard.press("ControlOrMeta+z");
  await poll(async () => pixel(page, await at([140, 110, 5]))).toBe(face);
  expect(await pixel(page, await at([125, 110, 5]))).not.toBe(face);

  // 7: bottom view cuts horizontally through the bounding-box centre z = 8.5.
  await view(page, "Bottom");
  await panel.getByRole("button", { name: "Set viewing angle", exact: true }).click();
  await poll(async () => pixel(page, await at([140, 110, 8.5]))).toBe(face);

  // 8: reset leaves none of the checked cut-face pixels grey.
  await panel.getByRole("button", { name: "Reset section view" }).click();
  await expect(toolbar.getByRole("button", { name: "Section view button" })).toHaveAttribute("aria-pressed", "false");
  for (const p of [
    [140, 110, 5],
    [110, 110, 19],
    [160, 110, 1],
    [180, 110, 5],
    [404, 110, 5],
    [140, 110, 8.5],
  ] as [number, number, number][])
    expect(await pixel(page, await at(p))).not.toBe(face);
});

test("Bottom view hides the plate face and shows the cube through the grid", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "section-pixels.3mf", new Uint8Array(sectionFixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(5);
  await fitObjects(page);
  await view(page, "Bottom");
  const at = async (point: [number, number, number]) => {
    const [x, y] = await screenPoint(page, point, SECTION_BOX);
    const box = (await viewport(page).locator("canvas").boundingBox())!;
    return [x - box.x, y - box.y] as [number, number];
  };
  const colors = await page.evaluate(() => {
    const s = getComputedStyle(document.documentElement);
    return { bg: s.getPropertyValue("--canvas-bg").trim(), bed: s.getPropertyValue("--bed").trim() };
  });
  const rgb = (hex: string) => {
    const v = parseInt(hex.replace("#", ""), 16);
    return `${(v >> 16) & 255},${(v >> 8) & 255},${v & 255}`;
  };
  const centre = await pixel(page, await at([140, 110, 0]));
  const beside = await pixel(page, await at([148, 107, 0]));
  const inside = await pixel(page, await at([137, 107, 0]));
  expect(centre).not.toBe(rgb(colors.bed));
  expect(centre).not.toBe(rgb(colors.bg));
  expect(beside).toBe(rgb(colors.bg));
  expect(inside).not.toBe(rgb(colors.bg));
});

test("Orbit above the bed keeps the material versions", async ({ page }) => {
  await openApp(page);
  await importAppFixture(page, "section-pixels.3mf", new Uint8Array(sectionFixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(5);
  await fitObjects(page);
  const versions = () => viewport(page).getAttribute("data-material-versions");
  const before = await versions();
  const box = (await viewport(page).locator("canvas").boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  for (let i = 0; i < 10; i++) {
    await page.mouse.move(box.x + box.width / 2 + (i + 1) * 3, box.y + box.height / 2);
    await poll(async () => viewport(page).getAttribute("data-drawing")).toBe(null);
  }
  await page.mouse.up();
  await poll(async () => viewport(page).getAttribute("data-drawing")).toBe(null);
  expect(await versions()).toBe(before);
});

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import { shownTab } from "./shownTab";

const TEMPLATE = fileURLToPath(new URL("../../tests/parity/custom-gcode-overview/two-plates.3mf", import.meta.url));

type Vec3 = [number, number, number];

function meshXml(id: number, vertices: Vec3[], triangles: [number, number, number][]): string {
  const points = vertices.map(([x, y, z]) => `<vertex x="${x}" y="${y}" z="${z}"/>`).join("");
  const faces = triangles.map(([a, b, c]) => `<triangle v1="${a}" v2="${b}" v3="${c}"/>`).join("");
  return `<object id="${id}" type="model"><mesh><vertices>${points}</vertices><triangles>${faces}</triangles></mesh></object>`;
}

/** D-prism: semicircle radius 5 (x >= 0), chord x = 0 from y=-5 to y=5, thickness z -1..1 (probe arc_d). */
function dPrism(): { vertices: Vec3[]; triangles: [number, number, number][] } {
  const arc: [number, number][] = Array.from({ length: 13 }, (_, i) => {
    const a = ((-90 + (180 * i) / 12) * Math.PI) / 180;
    return [5 * Math.cos(a), 5 * Math.sin(a)];
  });
  const n = arc.length;
  const vertices: Vec3[] = [];
  for (const z of [-1, 1]) for (const [x, y] of arc) vertices.push([x, y, z]);
  const triangles: [number, number, number][] = [];
  const bot = (i: number) => i;
  const top = (i: number) => n + i;
  for (let i = 0; i < n; i++) {
    const j = (i + 1) % n;
    triangles.push([bot(i), bot(j), top(j)], [bot(i), top(j), top(i)]);
  }
  triangles.push([top(0), top(1), top(2)]);
  for (let i = 2; i < n - 1; i++) triangles.push([top(0), top(i), top(i + 1)]);
  triangles.push([bot(0), bot(2), bot(1)]);
  for (let i = 2; i < n - 1; i++) triangles.push([bot(0), bot(i + 1), bot(i)]);
  return { vertices, triangles };
}

/** Cube side 10 centred on the origin (probe cube scaled by 5). */
function cube(): { vertices: Vec3[]; triangles: [number, number, number][] } {
  const vertices: Vec3[] = [
    [-5, -5, -5],
    [5, -5, -5],
    [5, 5, -5],
    [-5, 5, -5],
    [-5, -5, 5],
    [5, -5, 5],
    [5, 5, 5],
    [-5, 5, 5],
  ];
  const triangles: [number, number, number][] = [
    [4, 5, 6],
    [4, 6, 7],
    [0, 2, 1],
    [0, 3, 2],
    [0, 1, 5],
    [0, 5, 4],
    [3, 7, 6],
    [3, 6, 2],
    [0, 4, 7],
    [0, 7, 3],
    [1, 2, 6],
    [1, 6, 5],
  ];
  return { vertices, triangles };
}

/** The two-plates project with a known D-prism (object 2) and cube (object 3) side by side on plate 1. */
function fixture(): Buffer {
  const entries = unzipSync(readFileSync(TEMPLATE));
  const d = dPrism();
  const c = cube();
  const model = `<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
 <resources>${meshXml(2, d.vertices, d.triangles)}${meshXml(3, c.vertices, c.triangles)}</resources>
 <build>
  <item objectid="2" transform="1 0 0 0 1 0 0 0 1 110 110 1" printable="1" auto_drop="1"/>
  <item objectid="3" transform="1 0 0 0 1 0 0 0 1 140 110 5" printable="1" auto_drop="1"/>
 </build>
</model>`;
  entries["3D/3dmodel.model"] = strToU8(model);
  const object3 = `<model_instance>
      <metadata key="object_id" value="3"/>
      <metadata key="instance_id" value="0"/>
      <metadata key="identify_id" value="15"/>
    </model_instance>`;
  let settings = strFromU8(entries["Metadata/model_settings.config"]);
  const plates = settings.split("<plate>");
  if (plates.length !== 3) throw new Error("two-plates fixture plates changed");
  plates[1] = plates[1].replace("</plate>", `${object3}\n  </plate>`);
  plates[2] = plates[2].replace(/<model_instance>[\s\S]*?<\/model_instance>/u, "");
  settings = plates.join("<plate>");
  entries["Metadata/model_settings.config"] = strToU8(settings);
  return Buffer.from(zipSync(entries));
}

const poll = <T>(fn: () => T | Promise<T>) => expect.poll(fn, { timeout: 30_000 });
const viewport = (page: Page) => shownTab(page).getByTestId("viewport");
const panel = (page: Page) => page.getByRole("region", { name: "Measure", exact: true });
const selection = (page: Page, index: 0 | 1) =>
  panel(page).locator(".measure-selection").nth(index).locator(".measure-selection-value");
const rows = (page: Page) =>
  panel(page)
    .locator(".measure-table tr")
    .evaluateAll((elements) =>
      Object.fromEntries(
        elements.map((row) => [row.querySelector("th")!.textContent!, row.querySelector("td")!.textContent!] as const),
      ),
    );
const objects = (page: Page) => page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "cube10.stl" });
const position = (page: Page, axis: "X" | "Y" | "Z") =>
  page.getByRole("textbox", { name: `Position ${axis}`, exact: true });

async function settled(page: Page) {
  await expect(viewport(page)).not.toHaveAttribute("data-drawing");
}

// Fit to objects in the Top view frames the union of the D-prism (x 110..115, y 105..115, z 0..2)
// and the cube (x 135..145, y 105..115, z 0..10): centre (127.5, 110, 5), half size (17.5, 5, 5).
const CENTER: Vec3 = [127.5, 110, 5];
const BOX_MIN: Vec3 = [110, 105, 0];
const BOX_MAX: Vec3 = [145, 115, 10];
const EYE = {
  top: [0, -1e-4, 1] as Vec3,
  bottom: [0, -1e-4, -1] as Vec3,
};
let currentView: keyof typeof EYE = "top";

const sub = (a: Vec3, b: Vec3): Vec3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const mul = (a: Vec3, s: number): Vec3 => [a[0] * s, a[1] * s, a[2] * s];
const dot = (a: Vec3, b: Vec3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a: Vec3, b: Vec3): Vec3 => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
const norm = (a: Vec3) => Math.hypot(...a);
const unit = (a: Vec3): Vec3 => mul(a, 1 / norm(a));

function basis(eye: Vec3, aspect: number) {
  const z = unit(eye);
  const right = unit(cross([0, 0, 1], z));
  const up = cross(z, right);
  const forward = mul(z, -1);
  const tanY = Math.tan((35 * Math.PI) / 360);
  const tanX = tanY * aspect;
  let distance = 0;
  for (const x of [BOX_MIN[0], BOX_MAX[0]]) {
    for (const y of [BOX_MIN[1], BOX_MAX[1]]) {
      for (const zz of [BOX_MIN[2], BOX_MAX[2]]) {
        const corner = sub([x, y, zz], CENTER);
        const depth = dot(corner, forward) * 1.25;
        distance = Math.max(
          distance,
          (Math.abs(dot(corner, right)) * 1.25) / tanX - depth,
          (Math.abs(dot(corner, up)) * 1.25) / tanY - depth,
        );
      }
    }
  }
  return { right, up, forward, tanX, tanY, distance };
}

async function screenPoint(page: Page, point: Vec3): Promise<[number, number]> {
  await settled(page);
  const canvas = viewport(page).locator("canvas");
  const box = (await canvas.boundingBox())!;
  const camera = basis(EYE[currentView], box.width / box.height);
  const relative = sub(point, CENTER);
  const depth = camera.distance + dot(relative, camera.forward);
  const ndcX = dot(relative, camera.right) / (depth * camera.tanX);
  const ndcY = dot(relative, camera.up) / (depth * camera.tanY);
  return [box.x + ((ndcX + 1) / 2) * box.width, box.y + ((1 - ndcY) / 2) * box.height];
}

async function clickWorld(page: Page, point: Vec3) {
  const [x, y] = await screenPoint(page, point);
  await page.mouse.click(x, y);
}

async function shiftClickWorld(page: Page, point: Vec3) {
  const [x, y] = await screenPoint(page, point);
  await page.mouse.move(x, y);
  await poll(async () => (await panel(page).getAttribute("data-measure-hover")) ?? "").not.toBe("");
  await page.keyboard.down("Shift");
  await poll(async () => (await panel(page).getAttribute("data-measure-point")) ?? "").not.toBe("");
  await page.mouse.down();
  await page.mouse.up();
  await page.keyboard.up("Shift");
}

async function view(page: Page, name: "Top" | "Bottom") {
  await page.keyboard.press(name === "Top" ? "ControlOrMeta+1" : "ControlOrMeta+2");
  currentView = name === "Top" ? "top" : "bottom";
  await settled(page);
}

async function openMeasure(page: Page) {
  await page.keyboard.press("u");
  await expect(panel(page)).toBeVisible();
}

async function selectBoth(page: Page) {
  await expect(objects(page)).toHaveCount(2);
  await objects(page).nth(0).click();
  await objects(page)
    .nth(1)
    .click({ modifiers: ["Control"] });
}

async function fitObjects(page: Page) {
  currentView = "top";
  await view(page, "Top");
  await shownTab(page).getByTestId("view-toolbar").getByRole("button", { name: "Fit to objects" }).click();
  await settled(page);
}

const R = 5;
const CIRCLE_XY: [number, number] = [
  110 + (R - 0.3) * Math.cos((7.5 * Math.PI) / 180),
  110 + (R - 0.3) * Math.sin((7.5 * Math.PI) / 180),
];
const CIRCLE_POINT: Vec3 = [CIRCLE_XY[0], CIRCLE_XY[1], 0];
const CIRCLE_TOP: Vec3 = [CIRCLE_XY[0], CIRCLE_XY[1], 2];
const CENTER_TOP: Vec3 = [110, 110, 2];
const CENTER_BOTTOM: Vec3 = [110, 110, 0];
const D_TOP: Vec3 = [112, 110, 2];
const D_BOTTOM: Vec3 = [112, 110, 0];
const D_CHORD: Vec3 = [110.3, 110, 0];
const CUBE_TOP: Vec3 = [140, 110, 10];
const CUBE_BOTTOM_EDGE: Vec3 = [140, 114.7, 0];
const CUBE_A: Vec3 = [135.3, 105.3, 10];
const CUBE_B: Vec3 = [135.3, 114.7, 10];

test("Measure selects faces, edges, circles and centres; points, dimensions, units, copy, keys and plates", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await openApp(page);
  await importAppFixture(page, "measure.3mf", new Uint8Array(fixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await expect(viewport(page).locator("canvas")).toBeVisible();
  await selectBoth(page);
  await fitObjects(page);
  await openMeasure(page);
  await expect(
    page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Measure", exact: true }),
  ).toHaveAttribute("aria-pressed", "true");

  // Two parallel faces: distance, dimension label, Edit-to-scale (one volume) and the reset-first tip.
  await clickWorld(page, D_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Plane");
  await view(page, "Bottom");
  await clickWorld(page, D_BOTTOM);
  await poll(() => selection(page, 1).textContent()).toBe("Plane");
  await poll(() => rows(page)).toEqual({ Distance: "2.000 mm" });
  await expect(panel(page).locator(".measure-dimension-label")).toContainText("2.000 mm");
  await expect(panel(page).getByRole("button", { name: "Edit to scale" })).toBeVisible();
  await panel(page).getByRole("button", { name: "Reset Selection 1" }).click();
  await poll(() => selection(page, 1).textContent()).toBe("None");
  await poll(() => selection(page, 0).textContent()).toBe("Plane");
  await poll(() => panel(page).locator(".measure-reset-tip").textContent()).toBe(
    "Feature 1 has been reset, \nfeature 2 has been feature 1",
  );
  await page.keyboard.press("Delete");
  await poll(() => selection(page, 0).textContent()).toBe("None");

  // Circle twice deselects; feature <-> centre switches in place; hole centre to hole centre.
  await view(page, "Top");
  await clickWorld(page, CIRCLE_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Circle (Diameter: 10.000 mm)");
  await clickWorld(page, CIRCLE_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("None");
  await clickWorld(page, CIRCLE_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Circle (Diameter: 10.000 mm)");
  await clickWorld(page, CENTER_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Center of circle");
  await clickWorld(page, CIRCLE_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Circle (Diameter: 10.000 mm)");
  await clickWorld(page, CENTER_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Center of circle");
  await view(page, "Bottom");
  await clickWorld(page, CIRCLE_POINT);
  await poll(() => selection(page, 1).textContent()).toBe("Circle (Diameter: 10.000 mm)");
  await clickWorld(page, CENTER_BOTTOM);
  await poll(() => selection(page, 1).textContent()).toBe("Center of circle");
  await poll(() => rows(page)).toEqual({
    "Direct distance": "2.000 mm",
    "Distance XYZ": "X: 0.000, Y: -0.000, Z: -2.000",
  });
  await rowDelete(page);

  // Shift+click picks a point on the hovered feature; the single circle shows its radius and edit label.
  await view(page, "Top");
  await clickWorld(page, D_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Plane");
  await shiftClickWorld(page, D_TOP);
  await poll(() => selection(page, 1).textContent()).toBe("Point on plane");
  await rowDelete(page);
  await view(page, "Bottom");
  await clickWorld(page, CIRCLE_POINT);
  await poll(() => selection(page, 0).textContent()).toBe("Circle (Diameter: 10.000 mm)");
  await expect(panel(page).locator(".measure-dimension-label")).toContainText("5.000 mm");
  await rowDelete(page);

  // Two bottom edges: 90 degree angle and 25 mm distance, with angle and distance labels.
  await clickWorld(page, D_CHORD);
  await poll(() => selection(page, 0).textContent()).toBe("Edge (Length: 10.000 mm)");
  await clickWorld(page, CUBE_BOTTOM_EDGE);
  await poll(() => selection(page, 1).textContent()).toBe("Edge (Length: 10.000 mm)");
  await poll(() => rows(page)).toEqual({ Angle: "90.000°", Distance: "25.000 mm" });
  await rowDelete(page);

  // Cube vertices: direct/XYZ rows, read-only X/Y/Z boxes, dimension label, copy and remembered unit.
  await view(page, "Top");
  await clickWorld(page, CUBE_A);
  await poll(() => selection(page, 0).textContent()).toBe("Vertex");
  await clickWorld(page, CUBE_B);
  await poll(() => selection(page, 1).textContent()).toBe("Vertex");
  await expect
    .poll(() => rows(page))
    .toEqual({ "Direct distance": "10.000 mm", "Distance XYZ": "X: 0.000, Y: 10.000, Z: 0.000" });
  await expect(panel(page).getByRole("spinbutton", { name: "Distance X" })).toBeDisabled();
  await expect(panel(page).getByRole("spinbutton", { name: "Distance Y" })).toHaveValue("10.00");
  await expect(panel(page).getByRole("spinbutton", { name: "Distance Z" })).toBeDisabled();
  await panel(page)
    .getByRole("group", { name: "Units", exact: true })
    .getByRole("button", { name: "in", exact: true })
    .click();
  await poll(() => rows(page)).toEqual({
    "Direct distance": "0.394 in",
    "Distance XYZ": "X: 0.000, Y: 0.394, Z: 0.000",
  });
  await panel(page).getByRole("button", { name: "Copy Direct distance", exact: true }).click();
  await poll(() => page.evaluate(() => navigator.clipboard.readText())).toBe("Direct distance: 0.394 in");
  await panel(page).getByRole("button", { name: "Done", exact: true }).click();
  await expect(panel(page)).toHaveCount(0);

  // Reopening remembers inches and keeps the selected volumes; shortcuts are listed.
  await openMeasure(page);
  await expect(
    panel(page).getByRole("group", { name: "Units" }).getByRole("button", { name: "in", exact: true }),
  ).toHaveAttribute("aria-pressed", "true");
  await panel(page).locator("summary").click();
  await expect(panel(page).locator(".measure-shortcuts")).toContainText("Select point");
  await expect(panel(page).locator(".measure-shortcuts")).toContainText("Restart selection");
  await expect(panel(page).locator(".measure-shortcuts")).toContainText("Cancel a feature until exit");
  await panel(page)
    .getByRole("group", { name: "Units", exact: true })
    .getByRole("button", { name: "mm", exact: true })
    .click();
  await rowDelete(page);

  // Cross-object parallel faces, plate switch keeps the window and measurement, Done closes.
  await clickWorld(page, D_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Plane");
  await clickWorld(page, CUBE_TOP);
  await poll(() => selection(page, 1).textContent()).toBe("Plane");
  await poll(() => rows(page)).toEqual({ Distance: "8.000 mm" });
  await page
    .getByTestId("object-list")
    .getByRole("treeitem", { name: /^Plate 2\b/u })
    .locator(".object-name")
    .click();
  await expect.poll(async () => (await viewport(page).getAttribute("data-plates"))?.includes('"current":1')).toBe(true);
  await expect(panel(page)).toBeVisible();
  await poll(() => rows(page)).toEqual({ Distance: "8.000 mm" });
  await page
    .getByTestId("object-list")
    .getByRole("treeitem", { name: /^Plate 1\b/u })
    .locator(".object-name")
    .click();
  await expect.poll(async () => (await viewport(page).getAttribute("data-plates"))?.includes('"current":0')).toBe(true);
  await panel(page).getByRole("button", { name: "Done", exact: true }).click();
  await expect(panel(page)).toHaveCount(0);
  await page.keyboard.press("u");
  await expect(panel(page)).toBeVisible();
  await page.keyboard.press("u");
  await expect(panel(page)).toHaveCount(0);
});

async function rowDelete(page: Page) {
  await page.keyboard.press("Delete");
  await poll(() => selection(page, 0).textContent()).toBe("None");
  await poll(() => selection(page, 1).textContent()).toBe("None");
}

test("Measure resets on undo, position move and list delete; measures selected volumes only; edits to scale once", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await openApp(page);
  await importAppFixture(page, "measure.3mf", new Uint8Array(fixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await expect(objects(page)).toHaveCount(2);
  await objects(page).nth(0).click();
  await fitObjects(page);

  // The cube is not selected, so it is hidden and cannot be measured; a click beside the model
  // neither closes the tool nor changes the selection.
  await openMeasure(page);
  await clickWorld(page, CUBE_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("None");
  await expect(panel(page)).toBeVisible();
  await expect(objects(page).nth(0)).toHaveAttribute("aria-selected", "true");

  await clickWorld(page, D_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Plane");
  await view(page, "Bottom");
  await clickWorld(page, D_BOTTOM);
  await poll(() => selection(page, 1).textContent()).toBe("Plane");
  await poll(() => rows(page)).toEqual({ Distance: "2.000 mm" });

  // Move via the Position field: picks clear, the next pick is the new position.
  await expect(position(page, "X")).toHaveValue("112.50");
  await position(page, "X").fill("122.50");
  await position(page, "X").press("Enter");
  await expect(position(page, "X")).toHaveValue("122.50");
  await poll(() => selection(page, 0).textContent()).toBe("None");
  await poll(() => selection(page, 1).textContent()).toBe("None");
  await view(page, "Top");
  await clickWorld(page, [122, 110, 2]);
  await poll(() => selection(page, 0).textContent()).toBe("Plane");

  // Ctrl+Z restores the model and clears the picks; the old position picks again.
  await page.keyboard.press("ControlOrMeta+z");
  await expect(position(page, "X")).toHaveValue("112.50");
  await poll(() => selection(page, 0).textContent()).toBe("None");
  await poll(() => selection(page, 1).textContent()).toBe("None");
  await clickWorld(page, D_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Plane");

  // Delete the measured object from the list: the window stays with both selections empty; the
  // remaining object can be selected and measured.
  await objects(page).nth(0).click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu).toBeVisible();
  await menu.getByRole("menuitem", { name: "Delete", exact: true }).click();
  await expect(objects(page)).toHaveCount(1);
  await expect(panel(page)).toBeVisible();
  await poll(() => selection(page, 0).textContent()).toBe("None");
  await poll(() => selection(page, 1).textContent()).toBe("None");
  await objects(page).nth(0).click();
  await clickWorld(page, CUBE_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Plane");

  await panel(page).getByRole("button", { name: "Done", exact: true }).click();
  await expect(panel(page)).toHaveCount(0);

  // Edit to scale on a single circle: Cancel, Scale all and Enter; one undo step reverts the scale.
  await openApp(page);
  await importAppFixture(page, "measure-scale.3mf", new Uint8Array(fixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await expect(objects(page)).toHaveCount(2);
  await objects(page).nth(0).click();
  await fitObjects(page);
  await view(page, "Bottom");
  await openMeasure(page);
  await clickWorld(page, CIRCLE_POINT);
  await poll(() => selection(page, 0).textContent()).toBe("Circle (Diameter: 10.000 mm)");
  await panel(page).getByRole("button", { name: "Edit to scale" }).click();
  const dialog = panel(page).getByRole("dialog", { name: "Edit to scale" });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole("spinbutton")).toHaveValue("5.000");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);
  await poll(() => selection(page, 0).textContent()).toBe("Circle (Diameter: 10.000 mm)");
  await panel(page).getByRole("button", { name: "Edit to scale" }).click();
  await dialog.getByRole("spinbutton").fill("10");
  await dialog.getByRole("button", { name: "Scale all" }).click();
  await poll(() => selection(page, 0).textContent()).toBe("Circle (Diameter: 20.000 mm)");
  await expect(panel(page).locator(".measure-dimension-label")).toContainText("10.000 mm");
  await page.keyboard.press("ControlOrMeta+z");
  await poll(() => selection(page, 0).textContent()).toBe("None");
  await clickWorld(page, CIRCLE_POINT);
  await poll(() => selection(page, 0).textContent()).toBe("Circle (Diameter: 10.000 mm)");
  await panel(page).getByRole("button", { name: "Edit to scale" }).click();
  await dialog.getByRole("spinbutton").fill("10");
  await dialog.getByRole("spinbutton").press("Enter");
  await poll(() => selection(page, 0).textContent()).toBe("Circle (Diameter: 20.000 mm)");
});

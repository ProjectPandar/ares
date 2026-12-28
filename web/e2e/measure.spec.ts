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

async function settled(page: Page) {
  await expect(viewport(page)).not.toHaveAttribute("data-drawing");
}

async function screenPoint(page: Page, point: Vec3): Promise<[number, number]> {
  await settled(page);
  return viewport(page).evaluate((element, world) => {
    const project = (element as HTMLElement & { measureProject?: (value: number[]) => [number, number] })
      .measureProject;
    if (!project) throw new Error("the viewport projection hook is missing");
    return project(world);
  }, point);
}

async function clickWorld(page: Page, point: Vec3, shift = false) {
  const [x, y] = await screenPoint(page, point);
  if (shift) await page.keyboard.down("Shift");
  await page.mouse.click(x, y);
  if (shift) await page.keyboard.up("Shift");
}

async function view(page: Page, name: "Top" | "Bottom" | "Iso") {
  if (name === "Iso") {
    await page.getByTestId("view-toolbar").getByRole("button", { name: "Iso view" }).click();
  } else {
    await page.keyboard.press(name === "Top" ? "ControlOrMeta+1" : "ControlOrMeta+2");
  }
  await settled(page);
}

async function openMeasure(page: Page) {
  await page.keyboard.press("u");
  await expect(panel(page)).toBeVisible();
}

const R = 5;
const CIRCLE_POINT: Vec3 = [
  110 + (R - 0.3) * Math.cos((7.5 * Math.PI) / 180),
  110 + (R - 0.3) * Math.sin((7.5 * Math.PI) / 180),
  0,
];
const D_TOP: Vec3 = [112, 110, 2];
const D_BOTTOM: Vec3 = [112, 110, 0];
const D_CHORD: Vec3 = [110.3, 110, 0];
const CUBE_TOP: Vec3 = [140, 110, 10];
const CUBE_LEFT: Vec3 = [135, 110, 5];
const CUBE_EDGE: Vec3 = [140, 114.7, 10];
const CUBE_A: Vec3 = [135.3, 105.3, 10];
const CUBE_B: Vec3 = [135.3, 114.7, 10];

test("Measure window selects known faces, edges, circles and points, units, copy, reset, keys and plates", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await openApp(page);
  await importAppFixture(page, "measure.3mf", new Uint8Array(fixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await expect(viewport(page).locator("canvas")).toBeVisible();
  await settled(page);
  await view(page, "Top");

  await openMeasure(page);
  await expect(
    page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Measure", exact: true }),
  ).toHaveAttribute("aria-pressed", "true");

  // Two parallel faces: the D-prism top and bottom, 2 mm apart.
  await clickWorld(page, D_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Plane");
  await view(page, "Bottom");
  await clickWorld(page, D_BOTTOM);
  await poll(() => selection(page, 1).textContent()).toBe("Plane");
  await poll(() => rows(page)).toEqual({ Distance: "2.000 mm" });
  // A circle on the bottom face shows its 10 mm diameter (radius 5), and the chord edge its 10 mm length.
  await page.keyboard.press("Delete");
  await poll(() => selection(page, 0).textContent()).toBe("None");
  await clickWorld(page, CIRCLE_POINT);
  await poll(() => selection(page, 0).textContent()).toBe("Circle (Diameter: 10.000 mm)");
  await clickWorld(page, D_CHORD);
  await poll(() => selection(page, 1).textContent()).toBe("Edge (Length: 10.000 mm)");

  // Nonparallel faces of the cube show a 90 degree angle.
  await page.keyboard.press("Delete");
  await poll(() => selection(page, 0).textContent()).toBe("None");
  await view(page, "Top");
  await view(page, "Iso");
  await clickWorld(page, CUBE_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Plane");
  await clickWorld(page, CUBE_LEFT);
  await poll(() => selection(page, 1).textContent()).toBe("Plane");
  await poll(() => rows(page)).toEqual({ Angle: "90.000°" });
  await view(page, "Top");

  // Two cube vertices are 10 mm apart along Y.
  await page.keyboard.press("Delete");
  await clickWorld(page, CUBE_A);
  await poll(() => selection(page, 0).textContent()).toBe("Vertex");
  await clickWorld(page, CUBE_B);
  await poll(() => selection(page, 1).textContent()).toBe("Vertex");
  await expect
    .poll(() => rows(page))
    .toEqual({ "Direct distance": "10.000 mm", "Distance XYZ": "X: 0.000, Y: 10.000, Z: 0.000" });

  // Shift+Click picks a point on the D plane; against the cube top edge it shows both distances.
  await page.keyboard.press("Delete");
  await clickWorld(page, D_TOP, true);
  await poll(() => selection(page, 0).textContent()).toBe("Point on plane");
  await clickWorld(page, CUBE_EDGE);
  await poll(() => selection(page, 1).textContent()).toBe("Edge (Length: 10.000 mm)");
  await poll(() => rows(page)).toEqual({
    "Perpendicular distance": "9.434 mm",
    "Direct distance": "24.860 mm",
  });
  await page.keyboard.press("Delete");

  // mm/inch toggle, copy, and the Reset button / Delete / Escape cancellation.
  await clickWorld(page, CUBE_A);
  await clickWorld(page, CUBE_B);
  await expect
    .poll(() => rows(page))
    .toEqual({ "Direct distance": "10.000 mm", "Distance XYZ": "X: 0.000, Y: 10.000, Z: 0.000" });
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
  await panel(page)
    .getByRole("group", { name: "Units", exact: true })
    .getByRole("button", { name: "mm", exact: true })
    .click();
  await expect
    .poll(() => rows(page))
    .toEqual({ "Direct distance": "10.000 mm", "Distance XYZ": "X: 0.000, Y: 10.000, Z: 0.000" });

  await panel(page).getByRole("button", { name: "Reset Selection 2", exact: true }).click();
  await poll(() => selection(page, 1).textContent()).toBe("None");
  await poll(() => selection(page, 0).textContent()).toBe("Vertex");
  await clickWorld(page, CUBE_B);
  await poll(() => selection(page, 1).textContent()).toBe("Vertex");
  await page.keyboard.press("Escape");
  await poll(() => selection(page, 1).textContent()).toBe("None");
  await expect(panel(page)).toBeVisible();
  await page.keyboard.press("Escape");
  await poll(() => selection(page, 0).textContent()).toBe("None");
  await expect(panel(page)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(panel(page)).toHaveCount(0);

  // Reopen, measure across the second object (D top at z=2 and cube top at z=10 are 8 mm apart).
  await openMeasure(page);
  await view(page, "Top");
  await clickWorld(page, D_TOP);
  await poll(() => selection(page, 0).textContent()).toBe("Plane");
  await clickWorld(page, CUBE_TOP);
  await poll(() => selection(page, 1).textContent()).toBe("Plane");
  await poll(() => rows(page)).toEqual({ Distance: "8.000 mm" });

  // Changing the plate keeps the window open and the selection usable.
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
  await expect(panel(page)).toBeVisible();
  await panel(page).getByRole("button", { name: "Done", exact: true }).click();
  await expect(panel(page)).toHaveCount(0);

  // U opens and closes the tool.
  await page.keyboard.press("u");
  await expect(panel(page)).toBeVisible();
  await page.keyboard.press("u");
  await expect(panel(page)).toHaveCount(0);
});

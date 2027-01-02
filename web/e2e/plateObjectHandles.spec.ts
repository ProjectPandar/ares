import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { normalize } from "./orcaGcode";
import { guiExport, matrix, orcaPlate, probedTowers } from "./platerOracle";
import { prismProject } from "./prismProject";
import { shownTab } from "./shownTab";
import { poll } from "./measureFixture";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/plate-object-handles/", import.meta.url));
const CUBE = "tests/parity/orca_cli_ender3.3mf";
const COPIES = "tests/parity/plater-scale/two-instances.3mf";
const MIRRORED_B = "tests/parity/plater-scale/two-instances-mirror-b.3mf";

type Axis = "X" | "Y" | "Z";
type GizmoProbe = {
  mode: string;
  coordinates: string;
  center: [number, number];
  x: [number, number];
  y: [number, number];
  z: [number, number];
  uniform?: [number, number];
};

const field = (page: Page, group: string, axis: Axis) =>
  page.getByRole("textbox", { name: `${group} ${axis}`, exact: true });
const coordinates = (page: Page) => page.getByRole("combobox", { name: "Coordinate system" });
const canvas = (page: Page) => shownTab(page).getByTestId("viewport").locator("canvas");
const gizmoButton = (page: Page, name: "Move" | "Scale") =>
  page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name, exact: true });

async function setField(page: Page, group: string, axis: Axis, value: string) {
  await field(page, group, axis).fill(value);
  await field(page, group, axis).press("Enter");
}

async function matrices(page: Page): Promise<number[][]> {
  const probe = JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!) as {
    objects: { instances: { matrix: number[] }[] }[];
  };
  return probe.objects[0].instances.map(({ matrix: m }) => m);
}

async function shownGizmo(page: Page): Promise<GizmoProbe | null> {
  const raw = await shownTab(page).getByTestId("viewport").getAttribute("data-gizmo");
  return raw ? (JSON.parse(raw) as GizmoProbe) : null;
}

const distance = (a: readonly number[], b: readonly number[]) =>
  Math.max(...a.map((value, index) => Math.abs(value - b[index])));

async function openProject(page: Page, dir: string, fixture: string, file: string) {
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  const project = `${dir}${file}`;
  copyFileSync(`${repositoryRoot}${fixture}`, project);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  return project;
}

/** Drags a shown handle away from the gizmo centre on screen by `factor` of its distance. */
async function dragHandle(page: Page, handle: "x" | "y" | "z" | "uniform", factor: number) {
  const box = (await canvas(page).boundingBox())!;
  const shown = (await shownGizmo(page))!;
  const at = shown[handle]!;
  const [gx, gy] = [box.x + at[0], box.y + at[1]];
  const [dx, dy] = [at[0] - shown.center[0], at[1] - shown.center[1]];
  await page.mouse.move(gx, gy);
  await page.mouse.down();
  await page.mouse.move(gx + factor * dx, gy + factor * dy, { steps: 10 });
  const preview = JSON.parse((await canvas(page).getAttribute("data-drag-matrix"))!) as number[];
  await page.mouse.up();
  return preview;
}

async function previewMatchesRelease(page: Page, preview: number[], index = 0) {
  await expect.poll(async () => distance((await matrices(page))[index], preview)).toBeLessThan(1e-6);
  return (await matrices(page))[index];
}

async function sliceAndCompare(
  page: Page,
  {
    dir,
    project,
    fixture,
    items,
    edits,
  }: {
    dir: string;
    project: string;
    fixture: string;
    items: { objectId: number; instanceId: number; identifyId: number; matrix: number[] }[];
    edits: string[];
  },
) {
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("navigation").getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  await download.saveAs(`${dir}browser.gcode`);
  const gcode = readFileSync(`${dir}browser.gcode`, "utf8");
  const oracle = `${dir}oracle.3mf`;
  writeFileSync(oracle, guiExport(fixture, [{ source: 0, items }], await probedTowers(page)));
  const legs = { official: orcaPlate(oracle, 1, "official", project), seeded: orcaPlate(oracle, 1, "seeded", project) };
  const results = Object.fromEntries(
    Object.entries(legs).map(([leg, native]) => [
      leg,
      native === null ? "skipped" : native === normalize(gcode, "Ares") ? "PASS" : "FAIL",
    ]),
  );
  writeFileSync(
    `${dir}result.json`,
    `${JSON.stringify(
      {
        fixture,
        edits,
        oracle: "OrcaSlicer --slice 1 of the GUI-exported project (official and seed-replay legs)",
        evidence: "ordered_bytes_generator_only",
        results,
      },
      null,
      2,
    )}\n`,
  );
  for (const [leg, outcome] of Object.entries(results))
    expect(outcome, `browser plate 1 vs ${leg} OrcaSlicer`).not.toBe("FAIL");
}

const c = Math.SQRT1_2;
const RZ45_MINUS_X = [-c, -c, 0, 0, -c, c, 0, 0, 0, 0, 1, 0];
const RZ45 = [c, c, 0, 0, -c, c, 0, 0, 0, 0, 1, 0];

test("Object Move arrow drag follows the turned object's X axis, previews the release, undoes once, and slices like OrcaSlicer", async ({
  page,
}) => {
  test.setTimeout(300_000);
  const dir = `${artifacts}move/`;
  const project = await openProject(page, dir, CUBE, "cube.3mf");
  await setField(page, "Rotate (relative)", "Z", "45");
  await expect(field(page, "Rotate (absolute)", "Z")).toHaveValue("45.00");
  await coordinates(page).selectOption("object");
  await expect.poll(() => coordinates(page).inputValue()).toBe("object");
  await page.getByRole("button", { name: "Fit to objects", exact: true }).click();
  await gizmoButton(page, "Move").click();
  await expect.poll(() => shownGizmo(page)).toMatchObject({ mode: "move", coordinates: "object" });
  const start = await matrices(page);

  const preview = await dragHandle(page, "x", 0.8);
  const final = await previewMatchesRelease(page, preview);
  expect(distance(final.slice(0, 12), RZ45), "Object arrow drag keeps Rz45 linear").toBeLessThan(1e-6);
  const dx = final[12] - 110;
  const dy = final[13] - 110;
  expect(Math.abs(dx - dy), "N1: offset delta is along Rz45 X").toBeLessThan(1e-6);
  expect(dx, "the arrow drag moved along +Rz45 X").toBeGreaterThan(0.2);
  expect(final[14]).toBeCloseTo(5, 9);

  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(async () => distance((await matrices(page))[0], start[0])).toBeLessThan(1e-6);
  await page.keyboard.press("ControlOrMeta+y");
  await expect.poll(async () => distance((await matrices(page))[0], final)).toBeLessThan(1e-6);
  await sliceAndCompare(page, {
    dir,
    project,
    fixture: CUBE,
    items: [{ objectId: 2, instanceId: 0, identifyId: 14, matrix: final }],
    edits: ["Rotate (relative) Z 45", "Object Move X arrow drag", "undo", "redo"],
  });
});

test("Object Scale grabber drag follows the turned object's X axis, previews the release, undoes once, and slices like OrcaSlicer", async ({
  page,
}) => {
  test.setTimeout(300_000);
  const dir = `${artifacts}scale/`;
  const project = await openProject(page, dir, CUBE, "cube.3mf");
  await setField(page, "Rotate (relative)", "Z", "45");
  await coordinates(page).selectOption("object");
  await expect.poll(() => coordinates(page).inputValue()).toBe("object");
  await page.getByRole("button", { name: "Fit to objects", exact: true }).click();
  await gizmoButton(page, "Scale").click();
  await expect.poll(() => shownGizmo(page)).toMatchObject({ mode: "scale", coordinates: "object" });
  const start = await matrices(page);

  const preview = await dragHandle(page, "x", 0.5);
  const final = await previewMatchesRelease(page, preview);
  expect(await field(page, "Size", "X").inputValue()).not.toBe("10.00");
  await expect.poll(async () => Number(await field(page, "Size", "Y").inputValue())).toBe(10);
  expect(distance(final.slice(4, 12), RZ45.slice(4, 12)), "Y/Z axes stay on Rz45").toBeLessThan(1e-6);
  expect(final[0] > RZ45[0] && final[1] > RZ45[1], "Object grabber scales the object's own X axis").toBe(true);
  expect(final.slice(12, 15)).toEqual([110, 110, 5]);

  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(async () => distance((await matrices(page))[0], start[0])).toBeLessThan(1e-6);
  await page.keyboard.press("ControlOrMeta+y");
  await expect.poll(async () => distance((await matrices(page))[0], final)).toBeLessThan(1e-6);
  await sliceAndCompare(page, {
    dir,
    project,
    fixture: CUBE,
    items: [{ objectId: 2, instanceId: 0, identifyId: 14, matrix: final }],
    edits: ["Rotate (relative) Z 45", "Object Scale X grabber drag", "undo", "redo"],
  });
});

test("a mirrored turned copy uses reflected handles and ports the opposite Object Move direction while slicing like OrcaSlicer", async ({
  page,
}) => {
  test.setTimeout(300_000);
  const dir = `${artifacts}mirrored/`;
  const project = await openProject(page, dir, CUBE, "cube.3mf");
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click({ button: "right" });
  await page
    .getByRole("menu", { name: "Object menu" })
    .getByRole("menuitem", { name: "Transform", exact: true })
    .click();
  await page
    .getByRole("menu", { name: "Transform", exact: true })
    .getByRole("menuitem", { name: "Along X Axis" })
    .click();
  await setField(page, "Rotate (relative)", "Z", "45");
  await coordinates(page).selectOption("object");
  await expect.poll(() => coordinates(page).inputValue()).toBe("object");
  await page.getByRole("button", { name: "Fit to objects", exact: true }).click();
  await gizmoButton(page, "Move").click();
  await expect.poll(() => shownGizmo(page)).toMatchObject({ mode: "move", coordinates: "object" });

  const movePreview = await dragHandle(page, "x", 0.8);
  const moved = await previewMatchesRelease(page, movePreview);
  expect(distance(moved.slice(0, 12), RZ45_MINUS_X), "mirrored linear keeps Rz45 * diag(-1,1,1)").toBeLessThan(1e-6);
  const dx = moved[12] - 110;
  const dy = moved[13] - 110;
  expect(Math.abs(dx - dy), "mirrored move direction is diagonal in world").toBeLessThan(1e-6);
  expect(dx, "upstream disagreement: outward arrow moves opposite the reflected axis").toBeGreaterThan(0.2);

  await gizmoButton(page, "Scale").click();
  await expect.poll(() => shownGizmo(page)).toMatchObject({ mode: "scale", coordinates: "object" });
  const scalePreview = await dragHandle(page, "x", 0.5);
  const scaled = await previewMatchesRelease(page, scalePreview);
  expect(scaled.slice(12, 15)).toEqual(moved.slice(12, 15));
  const axisLength = Math.hypot(scaled[0], scaled[1]);
  expect(axisLength, "mirrored grabber scales the reflected X column").toBeGreaterThan(1.05);
  expect(distance(scaled.slice(4, 12), RZ45_MINUS_X.slice(4, 12)), "Y/Z stay reflected").toBeLessThan(1e-6);
  await sliceAndCompare(page, {
    dir,
    project,
    fixture: CUBE,
    items: [{ objectId: 2, instanceId: 0, identifyId: 14, matrix: scaled }],
    edits: ["Mirror Along X Axis", "Rotate (relative) Z 45", "Object Move X arrow drag", "Object Scale X grabber drag"],
  });
});

test("Object handles of one copy of a two-copy object sync the other copy and slice like OrcaSlicer", async ({
  page,
}) => {
  test.setTimeout(300_000);
  const dir = `${artifacts}copies/`;
  const project = await openProject(page, dir, COPIES, "two-instances.3mf");
  await page.getByTestId("object-list").getByRole("button", { name: "Toggle parts" }).click();
  await page.getByTestId("object-list").getByRole("treeitem", { name: "Instance 1", exact: true }).click();
  await setField(page, "Rotate (relative)", "Z", "45");
  await coordinates(page).selectOption("object");
  await expect.poll(() => coordinates(page).inputValue()).toBe("object");
  await page.getByRole("button", { name: "Fit to objects", exact: true }).click();
  await gizmoButton(page, "Move").click();
  await expect.poll(() => shownGizmo(page)).toMatchObject({ mode: "move", coordinates: "object" });

  const movePreview = await dragHandle(page, "x", 0.8);
  const moved = await previewMatchesRelease(page, movePreview);
  expect(distance(moved.slice(0, 12), RZ45)).toBeLessThan(1e-6);
  expect(Math.abs(moved[12] - 90 - (moved[13] - 110))).toBeLessThan(1e-6);
  expect(moved[12] - 90, "copy A moved along its axis").toBeGreaterThan(0.2);
  await expect.poll(async () => distance((await matrices(page))[1], matrix([], [130, 110, 5]))).toBeLessThan(1e-6);

  await gizmoButton(page, "Scale").click();
  await expect.poll(() => shownGizmo(page)).toMatchObject({ mode: "scale", coordinates: "object" });
  await page.getByRole("button", { name: "Fit to objects", exact: true }).click();
  const scalePreview = await dragHandle(page, "x", 0.5);
  const scaled = await previewMatchesRelease(page, scalePreview);
  const other = (await matrices(page))[1];
  expect(distance(scaled.slice(4, 12), RZ45.slice(4, 12))).toBeLessThan(1e-6);
  expect(other[0], "copy B followed the GENERAL scale").toBeGreaterThan(1.05);
  expect(other[1]).toBeCloseTo(0, 9);
  expect(other[3]).toBeCloseTo(0, 9);
  expect(other[4]).toBeCloseTo(0, 9);
  expect(other[5]).toBeCloseTo(1, 9);
  await sliceAndCompare(page, {
    dir,
    project,
    fixture: COPIES,
    items: [
      { objectId: 2, instanceId: 0, identifyId: 14, matrix: scaled },
      { objectId: 2, instanceId: 1, identifyId: 15, matrix: other },
    ],
    edits: ["Rotate (relative) Z 45", "Object Move X arrow drag", "Object Scale X grabber drag"],
  });
});

/** Drags a shown handle and returns the preview matrix and the published gizmo before mouse up. */
async function dragHandleWithFrame(page: Page, handle: "x" | "y" | "z" | "uniform", factor: number) {
  const box = (await canvas(page).boundingBox())!;
  const shown = (await shownGizmo(page))!;
  const at = shown[handle]!;
  await page.mouse.move(box.x + at[0], box.y + at[1]);
  await page.mouse.down();
  await page.mouse.move(
    box.x + at[0] + factor * (at[0] - shown.center[0]),
    box.y + at[1] + factor * (at[1] - shown.center[1]),
    {
      steps: 10,
    },
  );
  const preview = JSON.parse((await canvas(page).getAttribute("data-drag-matrix"))!) as number[];
  const frame = (await shownGizmo(page))!;
  await page.mouse.up();
  return { preview, frame };
}

async function expectHandlesStay(page: Page, name: string, rest: GizmoProbe, preview: number[], frame: GizmoProbe) {
  expect(
    Math.hypot(frame.x[0] - rest.x[0], frame.x[1] - rest.x[1]),
    `${name}: x handle moves during drag`,
  ).toBeGreaterThan(2);
  await previewMatchesRelease(page, preview);
  await expect
    .poll(async () => {
      const settled = (await shownGizmo(page))!;
      return Math.max(
        ...(["center", "x", "y", "z", "uniform"] as const).flatMap((key) =>
          settled[key]!.map((value, index) => Math.abs(value - frame[key]![index])),
        ),
      );
    })
    .toBeLessThanOrEqual(1);
  const settled = (await shownGizmo(page))!;
  for (const key of ["center", "x", "y", "z", "uniform"] as const) {
    const a = settled[key]!;
    const b = frame[key]!;
    expect(Math.abs(a[0] - b[0]), `${name}: ${key} x after release`).toBeLessThanOrEqual(1);
    expect(Math.abs(a[1] - b[1]), `${name}: ${key} y after release`).toBeLessThanOrEqual(1);
  }
}

/** During an Object Scale X drag the handles follow the box, and the release keeps them there. */
async function expectScaleHandlesFollow(page: Page, name: string) {
  await coordinates(page).selectOption("object");
  await expect.poll(() => coordinates(page).inputValue()).toBe("object");
  await page.getByRole("button", { name: "Fit to objects", exact: true }).click();
  await gizmoButton(page, "Scale").click();
  await expect.poll(() => shownGizmo(page)).toMatchObject({ mode: "scale", coordinates: "object" });
  const rest = (await shownGizmo(page))!;
  const { preview, frame } = await dragHandleWithFrame(page, "x", 0.5);
  await expectHandlesStay(page, name, rest, preview, frame);
}

test("Object Scale handles follow the turned cube during a drag and stay there after release", async ({ page }) => {
  test.setTimeout(300_000);
  const dir = `${artifacts}preview-turned/`;
  await openProject(page, dir, CUBE, "cube.3mf");
  await setField(page, "Rotate (relative)", "Z", "45");
  await expectScaleHandlesFollow(page, "turned cube");
});

test("Object Scale handles follow a copy whose offset is not its box centre during a drag and stay there after release", async ({
  page,
}) => {
  test.setTimeout(300_000);
  const dir = `${artifacts}preview-offset/`;
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  const project = `${dir}prism.3mf`;
  writeFileSync(project, prismProject("1 0 0 0 1 0 0 0 1 100 100 0"));
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  // About the bounding-sphere centre, the asymmetric prism's offset moves away from its box centre.
  await setField(page, "Rotate (relative)", "Z", "90");
  // Seen from above, no other grabber lies in front of the turned prism's X one.
  await page.keyboard.press("Control+1");
  await expectScaleHandlesFollow(page, "off-centre prism");
});

test("Object Scale handles follow a body drag during the drag and stay there after release", async ({ page }) => {
  test.setTimeout(300_000);
  const dir = `${artifacts}preview-body/`;
  await openProject(page, dir, CUBE, "cube.3mf");
  await setField(page, "Rotate (relative)", "Z", "45");
  await coordinates(page).selectOption("object");
  await expect.poll(() => coordinates(page).inputValue()).toBe("object");
  await page.getByRole("button", { name: "Fit to objects", exact: true }).click();
  await gizmoButton(page, "Scale").click();
  await expect.poll(() => shownGizmo(page)).toMatchObject({ mode: "scale", coordinates: "object" });
  const rest = (await shownGizmo(page))!;
  const box = (await canvas(page).boundingBox())!;
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 80, y, { steps: 10 });
  const preview = JSON.parse((await canvas(page).getAttribute("data-drag-matrix"))!) as number[];
  const frame = (await shownGizmo(page))!;
  await page.mouse.up();
  await expectHandlesStay(page, "body drag", rest, preview, frame);
});

test("Object coordinates move each selected copy along its own rotation", async ({ page }) => {
  test.setTimeout(300_000);
  const dir = `${artifacts}copies-object-move/`;
  await openProject(page, dir, COPIES, "two-instances.3mf");
  const list = page.getByTestId("object-list");
  await list.getByRole("button", { name: "Toggle parts" }).click();
  await list.getByRole("treeitem", { name: "Instance 1", exact: true }).click();
  await setField(page, "Rotate (relative)", "Z", "45");
  // Whole object: both copies selected. The arrow follows the first selected volume's instance
  // axes (`Selection::get_bounding_box_in_reference_system`, copy A's Rz45), while each copy
  // moves along its own rotation (`Selection::translate`, `Selection.cpp:1283-1297`).
  await list.locator(".object-row:not(.plate-row)").first().click();
  await coordinates(page).selectOption("object");
  await page.getByRole("button", { name: "Fit to objects", exact: true }).click();
  await gizmoButton(page, "Move").click();
  await expect.poll(() => shownGizmo(page)).toMatchObject({ mode: "move", coordinates: "object" });
  const before = await matrices(page);
  const preview = await dragHandle(page, "x", 0.8);
  const after = await previewMatchesRelease(page, preview, 0);
  // Copy B keeps identity rotation and moves along world X by the same length as copy A's own X.
  const a = [(after[12] - before[0][12]) / c, (after[13] - before[0][13]) / c, 0];
  expect(a[0]).toBeGreaterThan(0.2);
  expect(Math.abs(a[0] - a[1])).toBeLessThan(1e-6);
  expect(Math.abs(after[12] - before[0][12] - (after[13] - before[0][13]))).toBeLessThan(1e-6);
  await expect
    .poll(async () => {
      const now = await matrices(page);
      return Math.max(Math.abs(now[1][12] - before[1][12] - a[0]), Math.abs(now[1][13] - before[1][13]));
    }, "copy B moves along its own X by the same length")
    .toBeLessThan(1e-6);
  expect(distance(after.slice(0, 12), RZ45), "copy A keeps Rz45 linear").toBeLessThan(1e-6);
  expect(preview.length).toBe(16);
});

test("Object coordinates move a turned and a mirrored copy along their own axes in preview", async ({ page }) => {
  test.setTimeout(300_000);
  const dir = `${artifacts}mirrored-preview/`;
  await openProject(page, dir, MIRRORED_B, "two-instances-mirror-b.3mf");
  const list = page.getByTestId("object-list");
  await list.getByRole("button", { name: "Toggle parts" }).click();
  await list.getByRole("treeitem", { name: "Instance 1", exact: true }).click();
  await setField(page, "Rotate (relative)", "Z", "45");
  await list.locator(".object-row:not(.plate-row)").first().click();
  await coordinates(page).selectOption("object");
  await page.getByRole("button", { name: "Fit to objects", exact: true }).click();
  await gizmoButton(page, "Move").click();
  await expect.poll(() => shownGizmo(page)).toMatchObject({ mode: "move", coordinates: "object" });
  const box = (await canvas(page).boundingBox())!;
  const shown = (await shownGizmo(page))!;
  const at = shown.x;
  const [gx, gy] = [box.x + at[0], box.y + at[1]];
  const [dx, dy] = [at[0] - shown.center[0], at[1] - shown.center[1]];
  await page.mouse.move(gx, gy);
  await page.mouse.down();
  await page.mouse.move(gx + 0.8 * dx, gy + 0.8 * dy, { steps: 10 });
  await poll(async () => canvas(page).getAttribute("data-drawing")).toBe(null);
  const preview = JSON.parse((await canvas(page).getAttribute("data-drag-matrices"))!) as number[][];
  const gizmoDuring = (await shownGizmo(page))!;
  await page.mouse.up();
  await expect
    .poll(async () => {
      const now = await matrices(page);
      return Math.max(...now.flatMap((m, i) => m.map((v, j) => Math.abs(v - preview[i][j]))));
    }, "preview matrices equal release")
    .toBeLessThan(1e-3);
  await expect
    .poll(async () => {
      const now = (await shownGizmo(page))!;
      return Math.max(Math.abs(now.center[0] - gizmoDuring.center[0]), Math.abs(now.center[1] - gizmoDuring.center[1]));
    }, "gizmo centre follows the previewed box")
    .toBeLessThan(1);
});

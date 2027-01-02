import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { clickCanvas, project, volumeWorldPoint } from "./cameraProjection";
import { drag, moveArrow, setView } from "./groupTransformPointer";
import {
  load,
  openGizmo,
  probeMessages,
  readProbe,
  sceneMatrices,
  sceneMatricesEqual,
  selectCase,
  selectionGeometry,
  installWorkerProbe,
  viewport,
} from "./groupTransformSupport";
import { fixture as sectionFixture, poll, viewport as fixtureViewport } from "./measureFixture";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";

const PLANAR = fileURLToPath(new URL("../../tests/parity/planar-cut/", import.meta.url));
const CUBE = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));

type Mode = "perspective" | "orthographic";
type CameraProbe = {
  position: [number, number, number];
  target: [number, number, number];
  viewUp: [number, number, number];
  zoom: number;
  projection: Mode;
  orthoHalfHeight: number;
};

const camera = async (page: Page) => JSON.parse((await viewport(page).getAttribute("data-camera"))!) as CameraProbe;

const openView = async (page: Page) => {
  const button = page.getByRole("button", { name: "Menu", exact: true });
  await expect(button).toBeVisible({ timeout: 5_000 });
  await button.click();
  const menu = page.getByRole("menu", { name: "Menu", exact: true });
  const view = menu.getByRole("menuitem", { name: "View", exact: true });
  await expect(view).toBeVisible({ timeout: 5_000 });
  await view.click();
  const submenu = page.getByRole("menu", { name: "View", exact: true });
  await expect(submenu).toBeVisible();
  return submenu;
};

const openCanvasView = async (page: Page) => {
  const button = page.getByRole("toolbar", { name: "Canvas toolbar" }).getByRole("button", { name: "View menu" });
  await expect(button).toBeVisible({ timeout: 5_000 });
  await button.click();
  return page.getByRole("menu", { name: "View menu" });
};

async function setProjection(page: Page, mode: Mode) {
  const menu = await openView(page);
  const label = mode === "perspective" ? "Use Perspective View" : "Use Orthogonal View";
  await menu.getByRole("menuitemradio", { name: label, exact: true }).click();
  await expect(viewport(page)).toHaveAttribute("data-camera", new RegExp(`"projection":"${mode}"`));
}

const sub = (a: readonly number[], b: readonly number[]) => a.map((value, index) => value - b[index]);
const dot = (a: readonly number[], b: readonly number[]) => a.reduce((sum, value, index) => sum + value * b[index], 0);
const cross = (a: readonly number[], b: readonly number[]) => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
const normalize = (a: readonly number[]) => {
  const length = Math.hypot(...a);
  return a.map((value) => value / length);
};

async function targetPlaneSize(page: Page) {
  const probe = await camera(page);
  const box = (await fixtureViewport(page).locator("canvas").boundingBox())!;
  const forward = normalize(sub(probe.target, probe.position));
  const right = normalize(cross(forward, probe.viewUp));
  const up = cross(right, forward);
  const target = probe.target;
  const point = (axis: readonly number[], sign: number) =>
    target.map((value, index) => value + axis[index] * sign * 10) as [number, number, number];
  const [left, rightPoint] = await Promise.all([project(page, point(right, -1)), project(page, point(right, 1))]);
  const [bottom, top] = await Promise.all([project(page, point(up, -1)), project(page, point(up, 1))]);
  expect(box.width).toBeGreaterThan(0);
  return [
    Math.hypot(left[0] - rightPoint[0], left[1] - rightPoint[1]),
    Math.hypot(top[0] - bottom[0], top[1] - bottom[1]),
  ];
}

async function openFixture(page: Page) {
  await openApp(page);
  await importAppFixture(page, "section-pixels.3mf", new Uint8Array(sectionFixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await page.getByTestId("view-toolbar").getByRole("button", { name: "Fit to objects" }).click();
  await poll(async () => await viewport(page).getAttribute("data-drawing")).toBe(null);
}

async function plateView(page: Page) {
  await page.keyboard.press("Control+7");
  await page.getByTestId("view-toolbar").getByRole("button", { name: "Fit to plate" }).click();
  await poll(async () => await viewport(page).getAttribute("data-drawing")).toBe(null);
  await expect
    .poll(async () => {
      const probe = await camera(page);
      return dot(normalize(sub(probe.position, probe.target)), normalize([0, -Math.SQRT1_2, Math.SQRT1_2]));
    })
    .toBeGreaterThan(0.9999);
}

async function bedCorners(page: Page) {
  const shape = JSON.parse((await viewport(page).getAttribute("data-bed"))!) as { polygon: [number, number][] };
  const plates = JSON.parse((await viewport(page).getAttribute("data-plates"))!) as {
    origins: [number, number][];
    current: number;
  };
  const [ox, oy] = plates.origins[plates.current];
  const xs = shape.polygon.map(([x]) => x + ox);
  const ys = shape.polygon.map(([, y]) => y + oy);
  const [minX, maxX, minY, maxY] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  return [
    [minX, minY, 0],
    [maxX, minY, 0],
    [maxX, maxY, 0],
    [minX, maxY, 0],
  ] as const;
}

test("View menus switch perspective and orthogonal, keep target size and persist use_perspective_camera", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await openFixture(page);
  let menu = await openView(page);
  const perspective = menu.getByRole("menuitemradio", {
    name: "Use Perspective View",
    exact: true,
  });
  const orthogonal = menu.getByRole("menuitemradio", {
    name: "Use Orthogonal View",
    exact: true,
  });
  await expect(perspective).toHaveAttribute("aria-checked", "true");
  await expect(orthogonal).toHaveAttribute("aria-checked", "false");
  const auto = menu.getByRole("menuitemcheckbox", { name: "Auto Perspective", exact: true });
  await expect(auto).toBeVisible();
  await expect(auto).toHaveAttribute("aria-checked", "false");
  await expect(auto).toHaveAttribute(
    "title",
    "Automatically switch between orthographic and perspective when changing from top/bottom/side views.",
  );
  await expect(viewport(page)).toHaveAttribute("data-camera", /"projection":"perspective"/);
  const perspectiveSize = await targetPlaneSize(page);
  await orthogonal.click();
  await expect(viewport(page)).toHaveAttribute("data-camera", /"projection":"orthographic"/);
  const orthogonalSize = await targetPlaneSize(page);
  expect(orthogonalSize[0]).toBeCloseTo(perspectiveSize[0], 2);
  expect(orthogonalSize[1]).toBeCloseTo(perspectiveSize[1], 2);

  menu = await openView(page);
  const autoToggle = menu.getByRole("menuitemcheckbox", { name: "Auto Perspective", exact: true });
  await autoToggle.click();
  await expect
    .poll(async () => page.evaluate(() => JSON.parse(localStorage.getItem("ares.config")!).autoPerspective))
    .toBe(true);
  menu = await openView(page);
  const autoOn = menu.getByRole("menuitemcheckbox", { name: "Auto Perspective", exact: true });
  await expect(autoOn).toHaveAttribute("aria-checked", "true");
  await autoOn.click();
  await expect
    .poll(async () => page.evaluate(() => JSON.parse(localStorage.getItem("ares.config")!).autoPerspective))
    .toBe(false);

  const canvasMenu = await openCanvasView(page);
  const row = canvasMenu.getByRole("menuitemcheckbox", {
    name: "Perspective",
    exact: true,
  });
  await expect(row).toHaveAttribute("aria-checked", "false");
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem("ares.config")!).usePerspectiveCamera)).toBe(false);
  await row.click();
  await expect(row).toHaveAttribute("aria-checked", "true");
  await expect(viewport(page)).toHaveAttribute("data-camera", /"projection":"perspective"/);
  await expect
    .poll(async () => {
      const size = await targetPlaneSize(page);
      return Math.abs(size[0] - perspectiveSize[0]) + Math.abs(size[1] - perspectiveSize[1]);
    })
    .toBeLessThan(0.5);

  await row.click();
  await expect(viewport(page)).toHaveAttribute("data-camera", /"projection":"orthographic"/);
  await page.reload();
  await openFixture(page);
  await expect(viewport(page)).toHaveAttribute("data-camera", /"projection":"orthographic"/);
  menu = await openView(page);
  await expect(
    menu.getByRole("menuitemradio", {
      name: "Use Orthogonal View",
      exact: true,
    }),
  ).toHaveAttribute("aria-checked", "true");
  await page.keyboard.press("Escape");
});

test("Parallel bed edges stay parallel in orthogonal plate view and converge in perspective", async ({ page }) => {
  test.setTimeout(300_000);
  await openFixture(page);
  await plateView(page);
  const corners = await bedCorners(page);
  const sideDirection = async () => {
    const [a, d] = await Promise.all([project(page, corners[0]), project(page, corners[3])]);
    const [b, c] = await Promise.all([project(page, corners[1]), project(page, corners[2])]);
    return [normalize(sub(d, a)), normalize(sub(c, b))] as const;
  };
  const angle = (left: readonly number[], right: readonly number[]) =>
    Math.abs(left[0] * right[1] - left[1] * right[0]);
  const [perspectiveLeft, perspectiveRight] = await sideDirection();
  expect(angle(perspectiveLeft, perspectiveRight)).toBeGreaterThan(0.02);
  await setProjection(page, "orthographic");
  await poll(async () => await viewport(page).getAttribute("data-drawing")).toBe(null);
  const [orthoLeft, orthoRight] = await sideDirection();
  expect(angle(orthoLeft, orthoRight)).toBeLessThan(1e-4);
  expect(orthoLeft[0] * orthoRight[0] + orthoLeft[1] * orthoRight[1]).toBeGreaterThan(0.9999);
});

const viewDirection = (probe: CameraProbe) => normalize(sub(probe.target, probe.position));

async function expectDirectionKept(page: Page, action: () => Promise<void>) {
  const before = viewDirection(await camera(page));
  await action();
  await poll(async () => await viewport(page).getAttribute("data-drawing")).toBe(null);
  const after = viewDirection(await camera(page));
  for (let axis = 0; axis < 3; axis++) expect(Math.abs(after[axis] - before[axis])).toBeLessThan(1e-6);
}

async function expectBoxInside(page: Page, min: [number, number, number], max: [number, number, number]) {
  const size = (await fixtureViewport(page).locator("canvas").boundingBox())!;
  for (let index = 0; index < 8; index++) {
    const point: [number, number, number] = [
      index & 1 ? max[0] : min[0],
      index & 2 ? max[1] : min[1],
      index & 4 ? max[2] : min[2],
    ];
    const [x, y] = await project(page, point);
    expect(x, `corner ${index} x`).toBeGreaterThanOrEqual(-1);
    expect(x, `corner ${index} x`).toBeLessThanOrEqual(size.width + 1);
    expect(y, `corner ${index} y`).toBeGreaterThanOrEqual(-1);
    expect(y, `corner ${index} y`).toBeLessThanOrEqual(size.height + 1);
  }
}

test("Fit to objects, Fit to plate and zoom to selection keep the orthographic view direction", async ({ page }) => {
  test.setTimeout(300_000);
  await openFixture(page);
  await setProjection(page, "orthographic");
  await plateView(page);
  const objectsBox = {
    min: [110, 105, 0] as [number, number, number],
    max: [145, 115, 10] as [number, number, number],
  };
  await expectDirectionKept(page, async () => {
    await page.getByTestId("view-toolbar").getByRole("button", { name: "Fit to objects" }).click();
  });
  await expectBoxInside(page, objectsBox.min, objectsBox.max);

  const corners = await bedCorners(page);
  const bedMin = corners[0] as [number, number, number];
  const bedMax = [corners[2][0], corners[2][1], 0] as [number, number, number];
  await expectDirectionKept(page, async () => {
    await page.getByTestId("view-toolbar").getByRole("button", { name: "Fit to plate" }).click();
  });
  await expectBoxInside(page, bedMin, bedMax);

  const cube = page.getByTestId("object-list").locator('.object-row[data-object-id="3"]');
  await cube.click();
  await expect(cube).toHaveAttribute("aria-selected", "true");
  await expectDirectionKept(page, async () => {
    await cube.locator(".object-name").dblclick();
  });
  await expectBoxInside(page, [135, 105, 0], [145, 115, 10]);
});

test("Returning to perspective after an orthographic fit and wheel zoom keeps the target-plane size", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await openFixture(page);
  await plateView(page);
  await setProjection(page, "orthographic");
  await page.getByTestId("view-toolbar").getByRole("button", { name: "Fit to objects" }).click();
  await poll(async () => await viewport(page).getAttribute("data-drawing")).toBe(null);
  const box = (await fixtureViewport(page).locator("canvas").boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  for (let step = 0; step < 3; step++) {
    await page.mouse.wheel(0, -100);
    await poll(async () => await viewport(page).getAttribute("data-drawing")).toBe(null);
  }
  const orthoSize = await targetPlaneSize(page);
  await setProjection(page, "perspective");
  const perspectiveSize = await targetPlaneSize(page);
  expect(Math.abs(perspectiveSize[0] - orthoSize[0])).toBeLessThan(0.5);
  expect(Math.abs(perspectiveSize[1] - orthoSize[1])).toBeLessThan(0.5);
});

const selectedRows = (page: Page) =>
  page
    .getByTestId("object-list")
    .locator("[data-list-row][aria-selected='true']")
    .evaluateAll((rows) => rows.map((row) => row.getAttribute("data-list-row")));

async function selectInMode(page: Page, mode: Mode) {
  await load(page);
  await setProjection(page, mode);
  const probe = await readProbe(page);
  const object = probe.objects.find((item) => item.name === "Mirror")!;
  const point = await project(page, volumeWorldPoint(object.instances[0].matrix, object.volumes[0].matrix));
  await clickCanvas(page, point);
  await expect.poll(() => selectedRows(page)).toEqual([`object:${object.id}`]);
  return selectedRows(page);
}

async function moveInMode(page: Page, mode: Mode) {
  await installWorkerProbe(page);
  await load(page);
  await setProjection(page, mode);
  await setView(page, "Iso");
  await selectCase(page, "two-objects");
  const geometry = selectionGeometry(await readProbe(page), "two-objects");
  await openGizmo(page, "Move");
  const before = await sceneMatrices(page);
  const [from, to] = await moveArrow(page, "x", [1, 0, 0], 10, geometry.center, geometry.size);
  const start = (await probeMessages(page)).length;
  await drag(page, [from, to]);
  await page.mouse.up();
  await expect
    .poll(async () => (await probeMessages(page)).slice(start).some(({ kind }) => kind === "platerEdit"))
    .toBe(true);
  await expect.poll(async () => sceneMatricesEqual(await sceneMatrices(page), before)).toBe(false);
  const after = await sceneMatrices(page);
  const delta = [12, 13, 14].map((index) => after.instances[0][0][index] - before.instances[0][0][index]);
  expect(delta[0]).toBeCloseTo(10, 3);
  expect(delta[1]).toBeCloseTo(0, 3);
  expect(delta[2]).toBeCloseTo(0, 3);
  return delta;
}

test("Click selection and a 10 mm move drag give the same world values in both projections", async ({ page }) => {
  test.setTimeout(300_000);
  const perspectiveSelected = await selectInMode(page, "perspective");
  const orthoSelected = await selectInMode(page, "orthographic");
  expect(orthoSelected).toEqual(perspectiveSelected);

  const perspectiveMove = await moveInMode(page, "perspective");
  const orthoMove = await moveInMode(page, "orthographic");
  for (const axis of [0, 1, 2]) expect(orthoMove[axis]).toBeCloseTo(perspectiveMove[axis], 3);
});

type CutState = { center: [number, number, number] };
type Grabbers = {
  z: [number, number];
  normal: [number, number, number];
  connectionLength: number;
};

async function cutDragInMode(page: Page, mode: Mode) {
  await openApp(page);
  const bytes = new Uint8Array(readFileSync(`${PLANAR}cut-prism.3mf`));
  await importAppFixture(page, "cut-prism.3mf", bytes);
  const row = page.getByTestId("object-list").locator(".object-row.object-nested").first();
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
  await setProjection(page, mode);
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Cut", exact: true }).click();
  await expect(page.locator(".cut-panel")).toBeVisible();
  const plane = async () =>
    JSON.parse((await page.locator("[data-cut-plane]").first().getAttribute("data-cut-plane"))!) as CutState;
  const grabbers = async () =>
    JSON.parse((await page.locator("[data-cut-grabbers]").first().getAttribute("data-cut-grabbers"))!) as Grabbers;
  await expect.poll(async () => (await grabbers()).z).toBeTruthy();
  const initial = await plane();
  const handles = await grabbers();
  const delta = 2;
  const reach = handles.connectionLength + delta;
  const target = await project(
    page,
    initial.center.map((value, index) => value + handles.normal[index] * reach) as [number, number, number],
  );
  const box = (await viewport(page).locator("canvas").boundingBox())!;
  await page.mouse.move(box.x + handles.z[0], box.y + handles.z[1]);
  await page.mouse.down();
  await page.mouse.move(box.x + target[0], box.y + target[1], { steps: 8 });
  await page.mouse.up();
  const alongNow = async () => dot(sub((await plane()).center, initial.center), handles.normal);
  await expect.poll(alongNow).toBeGreaterThan(0.2);
  return alongNow();
}

test("A cut-plane grabber drag gives the same world movement in both projections", async ({ page }) => {
  test.setTimeout(300_000);
  const perspective = await cutDragInMode(page, "perspective");
  const orthographic = await cutDragInMode(page, "orthographic");
  expect(orthographic).toBeCloseTo(perspective, 1);
});

const canvasDigest = (page: Page) =>
  viewport(page)
    .locator("canvas")
    .evaluate((node) => (node as HTMLCanvasElement).toDataURL());

test("Preview legend and tool marker work in both projections", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await page.getByTestId("import-input").setInputFiles(CUBE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 60_000,
  });
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", {
    timeout: 240_000,
  });
  await expect(page.locator("[data-testid=moves-slider][aria-busy=true]")).toHaveCount(0);
  await expect(viewport(page)).toHaveAttribute("data-segment-sizes", /^\d+:/, {
    timeout: 60_000,
  });
  const legend = page.getByTestId("legend");
  await expect(legend).toBeVisible();
  await page.getByTestId("view-type").selectOption({ label: "Speed" });
  await expect(legend.locator(".legend-title")).toHaveText("Speed (mm/s)");
  await expect(legend.locator(".legend-options [data-option=Travels]")).toBeVisible();
  const slider = page.getByRole("slider", { name: "Moves" });
  const max = Number(await slider.getAttribute("max"));
  expect(max).toBeGreaterThan(4);
  await slider.fill(String(Math.floor(max / 2)));
  await expect(page.locator("[data-testid=moves-slider][aria-busy=true]")).toHaveCount(0);
  const tool = page.getByTestId("tool-position");
  await expect(tool).toBeVisible();
  const perspectiveText = await tool.locator(".tool-position-axis-value").allTextContents();
  const perspectiveFrame = await canvasDigest(page);

  await setProjection(page, "orthographic");
  await expect(viewport(page)).not.toHaveAttribute("data-drawing");
  await expect(legend).toBeVisible();
  await expect(legend.locator(".legend-title")).toHaveText("Speed (mm/s)");
  await expect(legend.locator(".legend-options [data-option=Travels]")).toBeVisible();
  await expect(tool).toBeVisible();
  await expect
    .poll(async () => Math.abs((await canvasDigest(page)) === perspectiveFrame ? 0 : 1), { timeout: 30_000 })
    .toBe(1);
  const orthoText = await tool.locator(".tool-position-axis-value").allTextContents();
  expect(orthoText).toEqual(perspectiveText);
  await slider.fill(String(Math.floor(max / 4)));
  await expect(page.locator("[data-testid=moves-slider][aria-busy=true]")).toHaveCount(0);
  await expect
    .poll(async () => (await tool.locator(".tool-position-axis-value").allTextContents()).join(","))
    .not.toBe(perspectiveText.join(","));
});

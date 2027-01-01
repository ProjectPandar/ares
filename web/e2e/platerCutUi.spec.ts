import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import type { PreviewServer } from "vite";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { saveProject } from "./colourPaintingProject";
import { connectorAt, cutPlane as probePlane, planeRequest, runCut } from "./cutProbe";
import { oraclePath } from "./oracleEnv";
import { expectCutArchive, exportedGeometry } from "./planarCutOracle";
import {
  callOracle,
  importAppFixture,
  loadOracle,
  normalizedProbe,
  openApp,
  openOracle,
  oracleScene,
  probeFromScene,
  startOracleServer,
  uiProbe,
} from "./platerOpsOracle";

const PLANAR = fileURLToPath(new URL("../../tests/parity/planar-cut/", import.meta.url));
let server: PreviewServer;
let url: string;

test.beforeAll(async () => {
  ({ server, url } = await startOracleServer(`${test.info().project.outputDir}/plater-cut-ui-page`));
});

test.afterAll(async () => {
  await server?.close();
});

const objectList = (page: Page) => page.getByTestId("object-list");
const objectRow = (page: Page) => objectList(page).locator(".object-row.object-nested").first();
const volumeRows = (page: Page) => objectList(page).locator(".object-row.object-part[title]");
const mainToolbar = (page: Page) => page.getByRole("toolbar", { name: "Main toolbar" });
const gizmoToolbar = (page: Page) => page.getByRole("toolbar", { name: "Gizmos" });
const cutButton = (page: Page) => gizmoToolbar(page).getByRole("button", { name: "Cut", exact: true });
const cutPanel = (page: Page) => page.locator(".cut-panel");

async function waitProbe(page: Page, expected: ReturnType<typeof normalizedProbe>) {
  await expect.poll(async () => normalizedProbe(await uiProbe(page)), { timeout: 30_000 }).toEqual(expected);
}

async function openCut(page: Page) {
  await cutButton(page).click();
  await expect(cutPanel(page)).toBeVisible();
}

async function cutPlane(page: Page) {
  const raw = page.locator("[data-cut-plane]").first();
  await expect(raw).toHaveCount(1);
  const state = JSON.parse((await raw.getAttribute("data-cut-plane"))!) as {
    center: [number, number, number];
    rotation: number[];
  };
  return { center: state.center, rotation: state.rotation };
}

test("Cut separate from the panel on a multi-volume object matches core", async ({ page, browser }) => {
  test.setTimeout(180_000);
  const name = "clone-multivolume.3mf";
  const bytes = new Uint8Array(readFileSync(`${PLANAR}${name}`));
  await openApp(page);
  await importAppFixture(page, name, bytes);
  const row = objectRow(page);
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
  await expect(cutButton(page)).toBeEnabled();
  await openCut(page);
  const panel = cutPanel(page);
  await expect(panel.getByRole("heading", { name: "Cut", exact: true })).toBeVisible();
  const position = panel.getByLabel("Cut position", { exact: true });
  await expect(position).toBeEditable();
  await position.fill("5");

  const keepUpper = panel.getByLabel("Keep upper part", { exact: true });
  const keepLower = panel.getByLabel("Keep lower part", { exact: true });
  const placeUpper = panel.getByLabel("Place on cut upper part", { exact: true });
  const placeLower = panel.getByLabel("Place on cut lower part", { exact: true });
  const flipUpper = panel.getByLabel("Flip upper part", { exact: true });
  const flipLower = panel.getByLabel("Flip lower part", { exact: true });
  await expect(keepUpper).toBeChecked();
  await expect(keepLower).toBeChecked();
  await expect(placeUpper).toBeChecked();
  await expect(placeLower).not.toBeChecked();
  await expect(flipUpper).not.toBeChecked();
  await expect(flipLower).not.toBeChecked();

  await keepLower.uncheck();
  await expect(placeLower).toBeDisabled();
  await expect(flipLower).toBeDisabled();
  await expect(placeUpper).toBeEnabled();
  await keepLower.check();
  await expect(placeLower).toBeEnabled();
  await flipUpper.check();
  await expect(placeUpper).not.toBeChecked();
  await placeUpper.check();
  await expect(flipUpper).not.toBeChecked();
  await placeLower.check();
  await expect(flipLower).not.toBeChecked();

  const oracle = await browser.newPage();
  try {
    await openOracle(oracle, url);
    await loadOracle(oracle, name, bytes);
    const before = normalizedProbe(probeFromScene(await oracleScene(oracle)));
    await callOracle(oracle, "cut", 0, 0, await cutPlane(page), true, true, {
      upper: "placeOnCut",
      lower: "placeOnCut",
    });
    const after = normalizedProbe(probeFromScene(await oracleScene(oracle)));

    await panel.getByRole("button", { name: "Perform cut", exact: true }).click();
    await expect(cutPanel(page)).toHaveCount(0);
    await waitProbe(page, after);
    const selected = await objectList(page).locator(".object-row:not(.plate-row)[aria-selected='true']").count();
    expect(selected).toBe(2);

    await page.keyboard.press("ControlOrMeta+z");
    await waitProbe(page, before);
    await page.keyboard.press("ControlOrMeta+y");
    await waitProbe(page, after);
  } finally {
    await oracle.close();
  }
});

test("Cut to parts from the panel on a multi-instance object matches core", async ({ page, browser }) => {
  test.setTimeout(180_000);
  const name = "cut-prism.3mf";
  const bytes = new Uint8Array(readFileSync(`${PLANAR}${name}`));
  await openApp(page);
  await importAppFixture(page, name, bytes);
  const row = objectRow(page);
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
  await mainToolbar(page).getByRole("button", { name: "Add instance", exact: true }).click();
  await expect.poll(async () => (await uiProbe(page)).objects[0].instances.length).toBe(2);
  await expect(cutButton(page)).toBeDisabled();

  await row.getByRole("button", { name: "Toggle parts" }).click();
  const instance = objectList(page).locator(".object-row.object-part").filter({ hasText: "Instance 2" });
  await instance.click();
  await expect(instance).toHaveAttribute("aria-selected", "true");
  await expect(cutButton(page)).toBeEnabled();
  await openCut(page);
  const panel = cutPanel(page);
  await panel.getByLabel("Cut position", { exact: true }).fill("5");
  const parts = panel.getByLabel("Cut to parts", { exact: true });
  await parts.check();
  await expect(panel.getByLabel("Keep upper part", { exact: true })).toBeChecked();
  await expect(panel.getByLabel("Keep upper part", { exact: true })).toBeDisabled();
  await expect(panel.getByLabel("Keep lower part", { exact: true })).toBeDisabled();
  await expect(panel.getByLabel("Place on cut upper part", { exact: true })).toBeDisabled();

  const oracle = await browser.newPage();
  try {
    await openOracle(oracle, url);
    await loadOracle(oracle, name, bytes);
    await callOracle(oracle, "increaseInstances", 0);
    const before = normalizedProbe(probeFromScene(await oracleScene(oracle)));
    await callOracle(oracle, "cut", 0, 1, await cutPlane(page), { keepAsParts: true });
    const after = normalizedProbe(probeFromScene(await oracleScene(oracle)));

    await panel.getByRole("button", { name: "Perform cut", exact: true }).click();
    await expect(cutPanel(page)).toHaveCount(0);
    await waitProbe(page, after);
    const selected = await objectList(page).locator(".object-row:not(.plate-row)[aria-selected='true']").count();
    expect(selected).toBe(1);

    await page.keyboard.press("ControlOrMeta+z");
    await waitProbe(page, before);
    await page.keyboard.press("ControlOrMeta+y");
    await waitProbe(page, after);
  } finally {
    await oracle.close();
  }
});

test("Cut toolbar is disabled for a volume row and multiple selected parts", async ({ page }) => {
  test.setTimeout(120_000);
  const name = "clone-multivolume.3mf";
  const bytes = new Uint8Array(readFileSync(`${PLANAR}${name}`));
  await openApp(page);
  await importAppFixture(page, name, bytes);
  const row = objectRow(page);
  await row.click();
  await expect(cutButton(page)).toBeEnabled();
  await page.keyboard.press("c");
  await expect(cutPanel(page)).toBeVisible();
  await page.keyboard.press("c");
  await expect(cutPanel(page)).toHaveCount(0);
  await row.getByRole("button", { name: "Toggle parts" }).click();
  await expect(volumeRows(page)).toHaveCount(2);
  await volumeRows(page).first().click();
  await expect(volumeRows(page).first()).toHaveAttribute("aria-selected", "true");
  await expect(cutButton(page)).toBeDisabled();
  await page.keyboard.press("c");
  await expect(cutPanel(page)).toHaveCount(0);
  await volumeRows(page)
    .nth(1)
    .click({ modifiers: ["Control"] });
  await expect(cutButton(page)).toBeDisabled();
  await page.keyboard.press("c");
  await expect(cutPanel(page)).toHaveCount(0);
});

test("Cut plane position, rotation and visible plane follow the frame", async ({ page }) => {
  test.setTimeout(180_000);
  const name = "cut-prism.3mf";
  const bytes = new Uint8Array(readFileSync(`${PLANAR}${name}`));
  await openApp(page);
  await importAppFixture(page, name, bytes);
  const row = objectRow(page);
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
  await openCut(page);
  const panel = cutPanel(page);
  const plane = async () => {
    const raw = await page.locator("[data-cut-plane]").first().getAttribute("data-cut-plane");
    return raw ? JSON.parse(raw) : null;
  };
  await expect.poll(async () => (await plane())?.visible).toBe(true);
  const initial = (await plane())!;
  expect(initial.center.every(Number.isFinite)).toBe(true);
  expect(initial.rotation).toEqual([1, 0, 0, 0, 1, 0, 0, 0, 1]);
  expect(initial.rotationDegrees).toEqual([0, 0, 0]);
  expect(initial.planeRadius).toBeGreaterThan(0);
  const initialZ = initial.center[2];

  await expect(panel.getByLabel("Cut rotation X", { exact: true })).toHaveCount(0);
  await expect(panel.getByLabel("Cut position X", { exact: true })).toHaveCount(0);
  await expect(panel.getByText("Size", { exact: true })).toBeVisible();
  await panel.getByLabel("Cut position", { exact: true }).fill(String(initialZ + 1));
  await expect.poll(async () => (await plane())?.center[2]).toBe(initialZ + 1);
  await panel.getByRole("button", { name: "Reset cutting plane", exact: true }).click();
  await expect.poll(async () => (await plane())?.center[2]).toBe(initial.center[2]);
  const reset = (await plane())!;
  expect(reset.rotation).toEqual([1, 0, 0, 0, 1, 0, 0, 0, 1]);
  await panel.getByLabel("Cut position", { exact: true }).fill(String(initialZ + 1));
  await expect.poll(async () => (await plane())?.center[2]).toBe(initialZ + 1);
  await panel.getByRole("button", { name: "Perform cut", exact: true }).click();
  await expect(cutPanel(page)).toHaveCount(0);
  await expect(page.locator("[data-cut-plane]")).toHaveCount(0);
  await expect.poll(async () => (await uiProbe(page)).objects.length).toBe(2);
});

test("Cut plane grabbers drag, flip, Shift cut line and leave collapses rows", async ({ page }) => {
  test.setTimeout(180_000);
  const name = "cut-prism.3mf";
  const bytes = new Uint8Array(readFileSync(`${PLANAR}${name}`));
  await openApp(page);
  await importAppFixture(page, name, bytes);
  const row = objectRow(page);
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
  await openCut(page);
  const panel = cutPanel(page);
  const plane = async () => {
    const raw = await page.locator("[data-cut-plane]").first().getAttribute("data-cut-plane");
    return raw ? JSON.parse(raw) : null;
  };
  const grabbers = async () => {
    const raw = await page.locator("[data-cut-grabbers]").first().getAttribute("data-cut-grabbers");
    return raw ? JSON.parse(raw) : null;
  };
  await expect.poll(async () => (await grabbers())?.z).toBeTruthy();
  const box = (await page.getByTestId("viewport").first().boundingBox())!;
  const at = ([x, y]: [number, number]) => [box.x + x, box.y + y] as const;
  const initial = (await plane())!;
  const handles = (await grabbers())!;
  const zPoint = at(handles.z);
  await page.mouse.move(...zPoint);
  await page.mouse.down();
  await page.mouse.move(zPoint[0], zPoint[1] - 40, { steps: 5 });
  await page.mouse.up();
  await expect.poll(async () => Math.abs((await plane())!.center[2] - initial.center[2])).toBeGreaterThan(0.1);

  const flippedNormal = await (async () => {
    const before = (await plane())!.rotation;
    const current = (await grabbers())!;
    await page.mouse.click(...at([current.center[0] + 20, current.center[1] + 20] as [number, number]));
    await expect.poll(async () => (await plane())!.rotation[8]).toBeLessThan(0);
    const after = (await plane())!.rotation;
    expect(after[8]).toBeCloseTo(-before[8], 6);
    return after;
  })();
  expect(flippedNormal).toBeTruthy();

  // Undo the flip and drag rows, then use Shift-drag through the body to cut by line.
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(async () => (await plane())!.rotation[8]).toBeGreaterThan(0);
  await panel.getByRole("button", { name: "Reset cutting plane", exact: true }).click();
  await expect.poll(async () => (await plane())!.center[2]).toBeCloseTo(initial.center[2], 6);
  const center = at((await grabbers())!.center);
  await page.keyboard.down("Shift");
  await page.mouse.move(center[0] - 90, center[1]);
  await page.mouse.down();
  await page.mouse.move(center[0] + 90, center[1], { steps: 6 });
  await page.mouse.up();
  await page.keyboard.up("Shift");
  await expect.poll(async () => (await plane())!.rotation[8]).toBeLessThan(0.9);
  expect((await plane())?.visible).toBe(true);

  // Leaving the tool collapses the consecutive GizmoAction rows into the first one.
  const beforeEdits = (await plane())!.center;
  await panel.getByLabel("Cut position", { exact: true }).fill(String(beforeEdits[2] + 1));
  await expect.poll(async () => (await plane())!.center[2]).toBeCloseTo(beforeEdits[2] + 1, 6);
  await panel.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(cutPanel(page)).toHaveCount(0);
  await page.keyboard.press("ControlOrMeta+z");
  await expect(cutPanel(page)).toBeVisible();
  await expect.poll(async () => (await plane())!.center[2]).toBeCloseTo(beforeEdits[2], 5);
});

test("Shift click, move and click cuts the line too", async ({ page }) => {
  test.setTimeout(180_000);
  const name = "cut-prism.3mf";
  const bytes = new Uint8Array(readFileSync(`${PLANAR}${name}`));
  await openApp(page);
  await importAppFixture(page, name, bytes);
  const row = objectRow(page);
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
  await openCut(page);
  const plane = async () => {
    const raw = await page.locator("[data-cut-plane]").first().getAttribute("data-cut-plane");
    return raw ? JSON.parse(raw) : null;
  };
  const grabbers = async () =>
    JSON.parse((await page.locator("[data-cut-grabbers]").first().getAttribute("data-cut-grabbers"))!);
  await expect.poll(async () => (await grabbers())?.center).toBeTruthy();
  const box = (await page.getByTestId("viewport").first().boundingBox())!;
  const center = (await grabbers()).center as [number, number];
  await page.keyboard.down("Shift");
  await page.mouse.click(box.x + center[0] - 90, box.y + center[1]);
  await page.keyboard.down("Shift");
  await page.mouse.move(box.x + center[0] + 90, box.y + center[1]);
  await page.mouse.click(box.x + center[0] + 90, box.y + center[1]);
  await page.keyboard.up("Shift");
  await expect.poll(async () => (await plane())!.rotation[8]).toBeLessThan(0.9);
});

test("Two quick Z drags make two undo rows", async ({ page }) => {
  test.setTimeout(180_000);
  const name = "cut-prism.3mf";
  const bytes = new Uint8Array(readFileSync(`${PLANAR}${name}`));
  await openApp(page);
  await importAppFixture(page, name, bytes);
  const row = objectRow(page);
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
  await openCut(page);
  const plane = async () =>
    JSON.parse((await page.locator("[data-cut-plane]").first().getAttribute("data-cut-plane"))!);
  const grabbers = async () =>
    JSON.parse((await page.locator("[data-cut-grabbers]").first().getAttribute("data-cut-grabbers"))!);
  await expect.poll(async () => (await grabbers()).z).toBeTruthy();
  const box = (await page.getByTestId("viewport").first().boundingBox())!;
  const start = (await plane()).center[2];
  const zPoint = (await grabbers()).z as [number, number];
  await page.mouse.move(box.x + zPoint[0], box.y + zPoint[1]);
  await page.mouse.down();
  await page.mouse.move(box.x + zPoint[0], box.y + zPoint[1] - 2);
  await page.mouse.up();
  await page.mouse.move(box.x + zPoint[0], box.y + zPoint[1] - 3);
  await page.mouse.down();
  await page.mouse.move(box.x + zPoint[0], box.y + zPoint[1] - 5);
  await page.mouse.up();
  await expect.poll(async () => Math.abs((await plane()).center[2] - start)).toBeGreaterThan(0.005);
  const moved = (await plane()).center[2];
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(async () => (await plane()).center[2]).not.toBeCloseTo(moved, 5);
  const once = (await plane()).center[2];
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(async () => (await plane()).center[2]).toBeCloseTo(start, 5);
  expect(once).not.toBeCloseTo(start, 5);
});

test("Right click a cut part flips its side; Reset and a moved plane clear the selection", async ({ page }) => {
  test.setTimeout(180_000);
  const name = "split-disconnected.3mf";
  const bytes = new Uint8Array(readFileSync(`${PLANAR}${name}`));
  await openApp(page);
  await importAppFixture(page, name, bytes);
  const row = objectRow(page);
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
  await openCut(page);
  const panel = cutPanel(page);
  const plane = async () => {
    const raw = await page.locator("[data-cut-plane]").first().getAttribute("data-cut-plane");
    return raw ? JSON.parse(raw) : null;
  };
  const grabbers = async () => {
    const raw = await page.locator("[data-cut-grabbers]").first().getAttribute("data-cut-grabbers");
    return raw ? JSON.parse(raw) : null;
  };
  await expect.poll(async () => (await plane())?.parts).toBeNull();
  const box = (await page.getByTestId("viewport").first().boundingBox())!;
  const at = ([x, y]: [number, number]) => [box.x + x, box.y + y] as const;
  const center = (await grabbers())!.center as [number, number];
  await page.mouse.click(...at(center), { button: "right" });
  await expect.poll(async () => (await plane())?.parts).not.toBeNull();
  const first = (await plane())!.parts as boolean[];
  await page.mouse.click(...at(center), { button: "right" });
  await expect.poll(async () => (await plane())?.parts).not.toEqual(first);
  await panel.getByRole("button", { name: "Reset", exact: true }).click();
  await expect.poll(async () => (await plane())?.parts).toBeNull();
  await page.mouse.click(...at([box.width * 0.2, box.height * 0.8]), { button: "right" });
  await expect.poll(async () => (await plane())?.parts).toBeNull();
  await page.mouse.click(...at(center), { button: "right" });
  await expect.poll(async () => (await plane())?.parts).not.toBeNull();
  const initialZ = (await plane())!.center[2];
  await panel.getByLabel("Cut position", { exact: true }).fill(String(initialZ + 1));
  await expect.poll(async () => (await plane())?.center[2]).toBe(initialZ + 1);
  await expect.poll(async () => (await plane())?.parts).toBeNull();
});

test("Perform cut uses the contour selection and matches the native probe", async ({ page }, testInfo) => {
  test.setTimeout(180_000);
  const name = "split-disconnected.3mf";
  const bytes = new Uint8Array(readFileSync(`${PLANAR}${name}`));
  await openApp(page);
  await importAppFixture(page, name, bytes);
  const row = objectRow(page);
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
  await openCut(page);
  const box = (await page.getByTestId("viewport").first().boundingBox())!;
  const at = ([x, y]: [number, number]) => [box.x + x, box.y + y] as const;
  const grabbers = async () => {
    const raw = await page.locator("[data-cut-grabbers]").first().getAttribute("data-cut-grabbers");
    return raw ? JSON.parse(raw) : null;
  };
  const plane = async () => {
    const raw = await page.locator("[data-cut-plane]").first().getAttribute("data-cut-plane");
    return raw ? JSON.parse(raw) : null;
  };
  const center = (await grabbers())!.center as [number, number];
  await page.mouse.click(...at(center), { button: "right" });
  await expect.poll(async () => (await plane())?.parts).not.toBeNull();
  const selected = (await plane())!.parts as boolean[];
  await cutPanel(page).getByRole("button", { name: "Perform cut", exact: true }).click();
  await expect(cutPanel(page)).toHaveCount(0);
  const saved = testInfo.outputPath("contour-cut.3mf");
  await saveProject(page, saved);
  const probe = oraclePath("ARES_ORCA_CUT_PLANE_BIN", "Orca Cut chain probe", "tools/chain-probe/cut-plane.nix")!;
  const request = planeRequest({
    plane: probePlane(6),
    upper: { keep: true, place_on_cut: true, flip: false },
    lower: { keep: true, place_on_cut: false, flip: false },
    selected,
  } as never);
  (request as unknown as { operation: string; selected: boolean[] }).operation = "contour";
  (request as unknown as { selected: boolean[] }).selected = selected;
  const { receipt } = runCut(probe, `${PLANAR}${name}`, request, testInfo);
  expectCutArchive(await exportedGeometry(page, saved), receipt.objects);
});

test("Perform cut by contour with a connector on the switched island matches the native probe", async ({
  page,
}, testInfo) => {
  test.setTimeout(180_000);
  const name = "split-disconnected.3mf";
  const bytes = new Uint8Array(readFileSync(`${PLANAR}${name}`));
  await openApp(page);
  await importAppFixture(page, name, bytes);
  const row = objectRow(page);
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
  await openCut(page);
  const box = (await page.getByTestId("viewport").first().boundingBox())!;
  const at = ([x, y]: [number, number]) => [box.x + x, box.y + y] as const;
  const grabbers = async () => {
    const raw = await page.locator("[data-cut-grabbers]").first().getAttribute("data-cut-grabbers");
    return raw ? JSON.parse(raw) : null;
  };
  const plane = async () => {
    const raw = await page.locator("[data-cut-plane]").first().getAttribute("data-cut-plane");
    return raw ? JSON.parse(raw) : null;
  };
  const center = (await grabbers())!.center as [number, number];
  await page.mouse.click(...at(center), { button: "right" });
  await expect.poll(async () => (await plane())?.parts).not.toBeNull();
  const selected = (await plane())!.parts as boolean[];
  const panel = cutPanel(page);
  await panel.getByRole("button", { name: "Add connectors", exact: true }).click();
  await page.mouse.click(...at(center));
  await expect.poll(async () => (await plane())?.connectorCount).toBe(1);
  const planeState = (await plane())!;
  const worldConnector = (
    JSON.parse((await page.locator("[data-cut-connectors]").first().getAttribute("data-cut-connectors"))!) as {
      connectors: { position: [number, number, number] }[];
    }
  ).connectors[0].position;
  const scene = await uiProbe(page);
  const matrix = scene.objects[0].instances[0].matrix;
  const offset: [number, number, number] = [matrix[12], matrix[13], matrix[14]];
  const connectorPosition: [number, number, number] = [
    worldConnector[0] - offset[0],
    worldConnector[1] - offset[1],
    worldConnector[2] - offset[2],
  ];
  await panel.getByRole("button", { name: "Confirm connectors", exact: true }).click();
  await panel.getByRole("button", { name: "Perform cut", exact: true }).click();
  await expect(cutPanel(page)).toHaveCount(0);
  const saved = testInfo.outputPath("contour-connector-cut.3mf");
  await saveProject(page, saved);
  const probe = oraclePath("ARES_ORCA_CUT_PLANE_BIN", "Orca Cut chain probe", "tools/chain-probe/cut-plane.nix")!;
  const base = {
    center: planeState.center as [number, number, number],
    rotation_degrees: [0, 0, 0] as [number, number, number],
  };
  const connector = connectorAt(base, {
    type: "plug",
    center: [135.5, 136.0],
    radius: 1.25,
    height: 3.0,
    radius_tolerance: 0,
    height_tolerance: 0.1,
  });
  connector.position = connectorPosition;
  const request = planeRequest({
    plane: base,
    upper: { keep: true, place_on_cut: true, flip: false },
    lower: { keep: true, place_on_cut: false, flip: false },
    connectors: [connector],
  } as never);
  (request as unknown as { operation: string; selected: boolean[] }).operation = "contour";
  (request as unknown as { selected: boolean[] }).selected = selected;
  const { receipt } = runCut(probe, `${PLANAR}${name}`, request, testInfo);
  expectCutArchive(await exportedGeometry(page, saved), receipt.objects);
});

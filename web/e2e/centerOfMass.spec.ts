import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const FIXTURE = fileURLToPath(new URL("../../tests/parity/object-layer-profiles/dome.3mf", import.meta.url));

type MarkerProbe = {
  set: number;
  kind: number;
  index: number;
  screen: [number, number];
  radius: number;
  color: [number, number, number, number];
  center: [number, number, number];
  mass: number;
  box: { min: number[]; max: number[]; defined: boolean };
  assembly: boolean;
  name: string;
};
type DetailsProbe = { title: string; rows: { label: string; value: string }[] };
type ComProbe = {
  markers: MarkerProbe[];
  printing: boolean;
  topLayer: number;
  picked: { set: number; kind: number; index: number } | null;
  details: DetailsProbe | null;
};
type Probe = { kinds: string[]; delayCom: boolean };

const viewport = (page: Page) => shownTab(page).getByTestId("viewport");
const canvas = (page: Page) => viewport(page).locator("canvas");
const details = (page: Page) => page.getByTestId("center-of-mass-details");

const centerOfMass = async (page: Page): Promise<ComProbe | null> => {
  const text = await viewport(page).getAttribute("data-center-of-mass");
  return text ? (JSON.parse(text) as ComProbe) : null;
};

async function spy(page: Page) {
  await page.addInitScript(() => {
    const probe: Probe = { kinds: [], delayCom: false };
    (window as unknown as { comProbe: Probe }).comProbe = probe;
    const post = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function (
      this: Worker,
      message: { kind: string },
      transfer?: Transferable[] | StructuredSerializeOptions,
    ) {
      probe.kinds.push(message.kind);
      const send = () => post.call(this, message, transfer as StructuredSerializeOptions);
      if (probe.delayCom && message.kind === "platerCenterOfMass") {
        setTimeout(send, 600);
        return;
      }
      return send();
    };
  });
}

const kinds = (page: Page) => page.evaluate(() => (window as unknown as { comProbe: Probe }).comProbe.kinds);
const toggle = (page: Page) => page.evaluate(() => window.dispatchEvent(new Event("ares:toggle-center-of-mass")));

async function open(page: Page) {
  await spy(page);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(FIXTURE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(canvas(page)).toBeVisible();
}

async function expertMode(page: Page) {
  const switcher = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await switcher.boundingBox())!;
  await switcher.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(switcher).toHaveAttribute("aria-valuetext", "Expert settings");
}

async function waitMarkers(page: Page, min = 1) {
  await expect
    .poll(async () => (await centerOfMass(page))?.markers.length ?? 0, { timeout: 30_000 })
    .toBeGreaterThanOrEqual(min);
  return (await centerOfMass(page))!;
}

async function clickMarker(page: Page, marker: MarkerProbe) {
  const box = (await canvas(page).boundingBox())!;
  await page.mouse.click(box.x + marker.screen[0], box.y + marker.screen[1]);
}

test("center of mass is off by default and toggling draws the Prepare markers", async ({ page }) => {
  await open(page);
  expect(await centerOfMass(page)).toBeNull();
  expect((await kinds(page)).filter((kind) => kind === "platerCenterOfMass")).toHaveLength(0);

  await toggle(page);
  const probe = await waitMarkers(page, 2);
  expect(probe.markers.some((marker) => marker.kind === 0)).toBe(true);
  expect(probe.markers.some((marker) => marker.kind === 1)).toBe(true);
  expect((await kinds(page)).filter((kind) => kind === "platerCenterOfMass").length).toBeGreaterThan(0);
  // A marker's centre lies inside its box, and the plate centre is the mass-weighted sum of its
  // object markers.
  for (const marker of probe.markers.filter((m) => m.kind <= 1 && m.box.defined)) {
    for (let axis = 0; axis < 3; axis++) {
      expect(marker.center[axis]).toBeGreaterThanOrEqual(marker.box.min[axis] - 1e-6);
      expect(marker.center[axis]).toBeLessThanOrEqual(marker.box.max[axis] + 1e-6);
    }
  }
  const objects = probe.markers.filter((m) => m.kind === 1);
  const plate = probe.markers.find((m) => m.kind === 0)!;
  const totalMass = objects.reduce((sum, m) => sum + m.mass, 0);
  for (let axis = 0; axis < 3; axis++) {
    const weighted = objects.reduce((sum, m) => sum + m.mass * m.center[axis], 0) / totalMass;
    expect(Math.abs(plate.center[axis] - weighted)).toBeLessThan(1e-6);
  }

  // Turning it off again removes the markers and stops asking the engine.
  const asked = (await kinds(page)).filter((kind) => kind === "platerCenterOfMass").length;
  await toggle(page);
  await expect.poll(async () => await centerOfMass(page)).toBeNull();
  await page.getByTestId("object-list").locator(".object-row:not(.plate-row)").first().click();
  await page.waitForTimeout(100);
  expect((await kinds(page)).filter((kind) => kind === "platerCenterOfMass")).toHaveLength(asked);
});

test("an unsaved filament density changes the masses", async ({ page }) => {
  await open(page);
  await expertMode(page);
  await toggle(page);
  const objectMass = async () => (await centerOfMass(page))?.markers.find((marker) => marker.kind === 1)?.mass ?? 0;
  await waitMarkers(page, 2);
  const mass = await objectMass();

  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Filament settings", exact: true });
  // The project stores a maximum volumetric speed of 0, which the page corrects when it opens.
  const correction = page.getByTestId("config-rules-dialog");
  await expect(correction).toContainText("Too small max volumetric speed. Value was reset to 0.5");
  await correction.getByRole("button", { name: "OK", exact: true }).click();
  await dialog.getByRole("tab", { name: "Filament", exact: true }).click();
  const density = dialog.getByRole("textbox", { name: "filament_density", exact: true });
  const saved = Number(await density.inputValue());
  await density.fill(String(saved * 2));
  await density.blur();
  await expect.poll(objectMass).toBeCloseTo(mass * 2, 6);
  await density.fill(String(saved));
  await density.blur();
  await expect.poll(objectMass).toBeCloseTo(mass, 6);
});

test("clicking a marker opens details without selecting, a canvas click closes and selects, Esc order and tools", async ({
  page,
}) => {
  await open(page);
  await toggle(page);
  const probe = await waitMarkers(page, 2);
  const object = probe.markers.find((marker) => marker.kind === 1)!;
  const rows = page.getByTestId("object-list").locator(".object-row:not(.plate-row)");
  const objectRow = rows.filter({ hasText: object.name }).first();

  await clickMarker(page, object);
  await expect(details(page)).toBeVisible();
  await expect(details(page)).toContainText("Object center of mass");
  await expect(details(page)).toContainText(/Weight\s*[\d.]+\s*g/);
  await expect(details(page)).toContainText(/Volume\s*[\d.]+\s*cm³/);
  await expect(details(page)).toContainText(/Center in bounding box\s*X: -?[\d.]+, Y: -?[\d.]+, Z: -?[\d.]+ mm/);
  await expect(details(page)).toContainText(/Bounding box size\s*X: [\d.]+, Y: [\d.]+, Z: [\d.]+ mm/);
  await expect(details(page)).toContainText(/Moment of inertia\s*X: -?[\d]+, Y: -?[\d]+, Z: -?[\d]+ g·mm²/);
  // The marker click selected nothing.
  expect(
    await rows.evaluateAll((items) => items.filter((item) => item.getAttribute("aria-selected") === "true").length),
  ).toBe(0);
  // The wheel over the details still zooms and a drag starting on them turns the view.
  const cameraOf = async () =>
    JSON.parse((await viewport(page).getAttribute("data-camera"))!) as { position: number[]; zoom: number };
  const beforeWheel = await cameraOf();
  const panel = (await details(page).boundingBox())!;
  const panelPoint = [panel.x + panel.width / 2, panel.y + panel.height / 2] as const;
  await page.mouse.move(panelPoint[0], panelPoint[1]);
  await page.mouse.wheel(0, -120);
  await expect
    .poll(async () => {
      const now = await cameraOf();
      return now.zoom !== beforeWheel.zoom || JSON.stringify(now.position) !== JSON.stringify(beforeWheel.position);
    })
    .toBe(true);
  const beforeDrag = await cameraOf();
  const movedPanel = (await details(page).boundingBox())!;
  const dragPoint = [movedPanel.x + movedPanel.width / 2, movedPanel.y + movedPanel.height / 2] as const;
  await page.mouse.move(dragPoint[0], dragPoint[1]);
  await page.mouse.down();
  await page.mouse.move(dragPoint[0] + 40, dragPoint[1] + 20, { steps: 5 });
  await page.mouse.up();
  await expect
    .poll(async () => JSON.stringify((await cameraOf()).position))
    .not.toBe(JSON.stringify(beforeDrag.position));
  await expect(details(page)).toBeVisible();

  // A left press beside the marker hides the details and then selects the object under it.
  const box = (await canvas(page).boundingBox())!;
  const beside = [Math.max(10, object.screen[0] - 12), object.screen[1]];
  await page.mouse.click(box.x + beside[0], box.y + beside[1]);
  await expect(details(page)).toBeHidden();
  await expect
    .poll(async () =>
      rows.evaluateAll((items) => items.filter((item) => item.getAttribute("aria-selected") === "true").length),
    )
    .toBeGreaterThan(0);
  await expect(objectRow).toHaveAttribute("aria-selected", "true");

  // Move is an allowed tool: markers stay. A right press outside the details hides them.
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Move", exact: true }).click();
  await expect(viewport(page)).toHaveAttribute("data-gizmo", /"mode":"move"/);
  expect((await centerOfMass(page))!.markers.length).toBe(probe.markers.length);
  await clickMarker(page, object);
  await expect(details(page)).toBeVisible();
  await page.mouse.click(box.x + 5, box.y + box.height - 5, { button: "right" });
  await expect(details(page)).toBeHidden();

  // Esc closes the details first and keeps the selection; the next Esc deselects.
  await objectRow.click();
  await expect(objectRow).toHaveAttribute("aria-selected", "true");
  await clickMarker(page, object);
  await expect(details(page)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(details(page)).toBeHidden();
  await expect(objectRow).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("Escape");
  await expect(objectRow).toHaveAttribute("aria-selected", "false");

  // A painting tool hides the markers and its click does not reach them.
  await rows.filter({ hasText: "fixed.stl" }).click();
  await page
    .getByRole("toolbar", { name: "Gizmos" })
    .getByRole("button", { name: "Support Painting", exact: true })
    .click();
  await expect.poll(async () => (await centerOfMass(page))?.markers.length ?? 0).toBe(0);
});

test("Preview markers follow the retained toolpaths and the layer slider", async ({ page }) => {
  test.setTimeout(180_000);
  await open(page);
  await toggle(page);
  await waitMarkers(page, 2);
  const nav = page.getByRole("navigation");
  await nav.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page.getByTestId("layer-count")).toBeVisible({ timeout: 60_000 });
  const askedBefore = (await kinds(page)).filter((kind) => kind === "platerCenterOfMass").length;
  await expect.poll(async () => (await centerOfMass(page))?.markers.length ?? 0).toBeGreaterThan(1);
  const top = await centerOfMass(page);
  expect(top!.printing).toBe(false);
  expect(new Set(top!.markers.map((marker) => marker.set))).toEqual(new Set([0]));
  // Moving the top layer thumb to the middle shows both sets; the engine is not asked again.
  const slider = page.getByRole("slider", { name: "Top layer", exact: true });
  await slider.focus();
  await page.keyboard.press("Home");
  for (let i = 0; i < 2; i++) await page.keyboard.press("ArrowUp");
  await expect.poll(async () => (await centerOfMass(page))?.printing).toBe(true);
  const middle = await centerOfMass(page);
  expect(new Set(middle!.markers.map((marker) => marker.set))).toEqual(new Set([0, 1]));
  expect(middle!.markers.filter((marker) => marker.set === 1).every((marker) => marker.center[2] > 0)).toBe(true);
  expect((await kinds(page)).filter((kind) => kind === "platerCenterOfMass")).toHaveLength(askedBefore);
  // Back at the top layer only the finished print is drawn.
  await slider.focus();
  await page.keyboard.press("End");
  await expect.poll(async () => (await centerOfMass(page))?.printing).toBe(false);
  expect(new Set((await centerOfMass(page))!.markers.map((marker) => marker.set))).toEqual(new Set([0]));
});

test("a dragged instance keeps its moved markers from the drag through the release and answer", async ({ page }) => {
  await open(page);
  await toggle(page);
  const probe = await waitMarkers(page, 2);
  const start = probe.markers.find((marker) => marker.kind === 1)!.screen;
  const box = (await canvas(page).boundingBox())!;
  const press = [start[0] - 12, start[1]] as const;
  await page.evaluate(() => {
    (window as unknown as { comProbe: Probe }).comProbe.delayCom = true;
  });
  await page.mouse.move(box.x + press[0], box.y + press[1]);
  await page.mouse.down();
  for (let step = 1; step <= 8; step++) {
    await page.mouse.move(box.x + press[0] + (40 * step) / 8, box.y + press[1]);
  }
  const offset = (screen: [number, number]) => Math.abs(screen[0] - start[0]) + Math.abs(screen[1] - start[1]);
  await expect
    .poll(async () => {
      const marker = (await centerOfMass(page))?.markers.find((candidate) => candidate.kind === 1);
      return marker ? offset(marker.screen) : 0;
    })
    .toBeGreaterThan(1);
  const during = (await centerOfMass(page))!.markers.find((candidate) => candidate.kind === 1)!.screen;
  expect(offset(during)).toBeGreaterThan(1);
  await page.mouse.up();
  await page.waitForTimeout(80);
  const rightAfter = (await centerOfMass(page))!.markers.find((candidate) => candidate.kind === 1)!.screen;
  expect(offset(rightAfter)).toBeGreaterThan(1);
  await page.evaluate(() => {
    (window as unknown as { comProbe: Probe }).comProbe.delayCom = false;
  });
  await page.waitForTimeout(800);
  const after = (await centerOfMass(page))!.markers.find((candidate) => candidate.kind === 1)?.screen;
  expect(after).toBeDefined();
  expect(offset(after!)).toBeGreaterThan(1);
});

test.describe("center of mass at devicePixelRatio 2", () => {
  test.use({ deviceScaleFactor: 2 });
  test("marker radius is 7 CSS pixels and a click 10 pixels beside it hits nothing", async ({ page }) => {
    await open(page);
    await toggle(page);
    const probe = await waitMarkers(page, 2);
    const object = probe.markers.find((marker) => marker.kind === 1)!;
    expect(object.radius).toBe(7);
    const box = (await canvas(page).boundingBox())!;
    await page.mouse.click(box.x + object.screen[0] + 10, box.y + object.screen[1]);
    await expect(details(page)).toBeHidden();
  });
});

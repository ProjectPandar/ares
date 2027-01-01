import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));

type Camera = {
  position: [number, number, number];
  target: [number, number, number];
  up: [number, number, number];
  zoom: number;
  distance: number;
};

const viewport = (page: Page) => shownTab(page).getByTestId("viewport");
const canvas = (page: Page) => viewport(page).locator("canvas");

async function openPreferences(page: Page) {
  await page.getByRole("button", { name: "Menu", exact: true }).click();
  await page.getByRole("menuitem", { name: "Preferences", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Preferences", exact: true });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("tab", { name: "Control", exact: true }).click();
  return dialog;
}

async function changeCamera(page: Page, change: (dialog: ReturnType<Page["getByRole"]>) => Promise<void>) {
  const dialog = await openPreferences(page);
  await change(dialog);
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
}

async function loadCube(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(fixture("cube10.stl"));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(canvas(page)).toBeVisible();
}

async function settled(page: Page) {
  await expect(viewport(page)).not.toHaveAttribute("data-drawing");
}

async function camera(page: Page): Promise<Camera> {
  await settled(page);
  return JSON.parse((await viewport(page).getAttribute("data-camera"))!) as Camera;
}

async function resetView(page: Page) {
  await page.keyboard.press("ControlOrMeta+0");
  await settled(page);
}

function offset(cam: Camera) {
  return cam.position.map((value, index) => value - cam.target[index]);
}

function angleBetween(a: number[], b: number[]) {
  const dot = a.reduce((sum, value, index) => sum + value * b[index], 0);
  const lengths = Math.hypot(...a) * Math.hypot(...b);
  return Math.acos(Math.max(-1, Math.min(1, dot / lengths)));
}

function sameDirection(a: number[], b: number[]) {
  return angleBetween(a, b) < 0.02;
}

async function drag(page: Page, button: "left" | "middle" | "right", dx: number, dy = 0) {
  const box = (await canvas(page).boundingBox())!;
  const x = box.x + box.width * 0.15;
  const y = box.y + box.height * 0.25;
  await page.mouse.move(x, y);
  await page.mouse.down({ button });
  await page.mouse.move(x + dx, y + dy, { steps: 6 });
  await page.mouse.up({ button });
  await settled(page);
}

test("Control Camera shows the 2.5.5 values and defaults", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  const dialog = await openPreferences(page);
  await expect(dialog.getByRole("combobox", { name: "Camera style" })).toHaveValue("0");
  await expect(dialog.getByRole("combobox", { name: "Camera style" }).locator("option:checked")).toHaveText("Default");
  await expect(dialog.getByRole("textbox", { name: "Orbit speed multiplier" })).toHaveValue("1.0");
  await expect(dialog.getByRole("checkbox", { name: "Zoom to mouse position" })).not.toBeChecked();
  await expect(dialog.getByRole("checkbox", { name: "Use free camera" })).not.toBeChecked();
  await expect(dialog.getByRole("checkbox", { name: "Reverse mouse zoom" })).not.toBeChecked();
  for (const [label, value, text] of [
    ["Left Mouse Drag", "2", "Rotate"],
    ["Middle Mouse Drag", "1", "Pan"],
    ["Right Mouse Drag", "1", "Pan"],
  ]) {
    const select = dialog.getByRole("combobox", { name: label });
    await expect(select).toHaveValue(value);
    await expect(select.locator("option:checked")).toHaveText(text);
  }
});

test("mouse drag actions, orbit multiplier and free camera steer the camera", async ({ page }) => {
  test.setTimeout(180_000);
  await loadCube(page);
  await resetView(page);
  const before = await camera(page);
  await drag(page, "left", 40);
  const rotated = await camera(page);
  expect(angleBetween(offset(before), offset(rotated))).toBeGreaterThan(0.1);
  expect(rotated.target).toEqual(before.target);
  const angle1 = angleBetween(offset(before), offset(rotated));

  await changeCamera(page, async (dialog) => {
    await dialog.getByRole("textbox", { name: "Orbit speed multiplier" }).fill("2");
    await dialog.getByRole("textbox", { name: "Orbit speed multiplier" }).press("Enter");
  });
  await resetView(page);
  const baseline = await camera(page);
  await drag(page, "left", 40);
  const fast = await camera(page);
  const angle2 = angleBetween(offset(baseline), offset(fast));
  expect(angle2).toBeGreaterThan(angle1 * 1.7);
  expect(angle2).toBeLessThan(angle1 * 2.3);

  await changeCamera(page, async (dialog) => {
    const left = dialog.getByRole("combobox", { name: "Left Mouse Drag" });
    await left.selectOption({ value: "0" });
  });
  await resetView(page);
  const noneBefore = await camera(page);
  await drag(page, "left", 40);
  expect((await camera(page)).target).toEqual(noneBefore.target);
  expect(angleBetween(offset(noneBefore), offset(await camera(page)))).toBeLessThan(0.001);

  await changeCamera(page, async (dialog) => {
    await dialog.getByRole("combobox", { name: "Left Mouse Drag" }).selectOption({ value: "1" });
  });
  await resetView(page);
  const panBefore = await camera(page);
  await drag(page, "left", 40);
  const panned = await camera(page);
  expect(panned.target).not.toEqual(panBefore.target);
  expect(sameDirection(offset(panBefore), offset(panned))).toBe(true);

  await changeCamera(page, async (dialog) => {
    await dialog.getByRole("combobox", { name: "Left Mouse Drag" }).selectOption({ value: "2" });
    await dialog.getByRole("combobox", { name: "Middle Mouse Drag" }).selectOption({ value: "2" });
    await dialog.getByRole("combobox", { name: "Right Mouse Drag" }).selectOption({ value: "0" });
  });
  await resetView(page);
  const middleBefore = await camera(page);
  await drag(page, "middle", 40);
  const middle = await camera(page);
  expect(angleBetween(offset(middleBefore), offset(middle))).toBeGreaterThan(0.1);
  expect(middle.target).toEqual(middleBefore.target);
  await resetView(page);
  const rightBefore = await camera(page);
  await drag(page, "right", 40);
  const right = await camera(page);
  expect(right.target).toEqual(rightBefore.target);
  expect(angleBetween(offset(rightBefore), offset(right))).toBeLessThan(0.001);

  await changeCamera(page, async (dialog) => {
    await dialog.getByRole("combobox", { name: "Middle Mouse Drag" }).selectOption({ value: "1" });
    await dialog.getByRole("combobox", { name: "Right Mouse Drag" }).selectOption({ value: "1" });
    await dialog.getByRole("checkbox", { name: "Use free camera" }).check();
  });
  await resetView(page);
  await drag(page, "left", 40, 40);
  const free = await camera(page);
  expect(Math.abs(free.up[2] - 1)).toBeGreaterThan(0.02);
  await changeCamera(page, async (dialog) => {
    await dialog.getByRole("checkbox", { name: "Use free camera" }).uncheck();
  });
  await resetView(page);
  await drag(page, "left", 40, 40);
  expect((await camera(page)).up[2]).toBeCloseTo(1, 5);
  await resetView(page);
  const rightPanBefore = await camera(page);
  await drag(page, "right", 40);
  expect(sameDirection(offset(rightPanBefore), offset(await camera(page)))).toBe(true);
  expect((await camera(page)).target).not.toEqual(rightPanBefore.target);
});

/** One wheel step over the canvas; the camera has changed when it returns. */
async function wheel(page: Page, point: { x: number; y: number }, before: Camera) {
  await page.mouse.move(point.x, point.y);
  await page.mouse.wheel(0, -100);
  await expect.poll(async () => (await camera(page)).distance).not.toBe(before.distance);
  return camera(page);
}

test("wheel zoom follows reverse zoom and zoom to mouse position", async ({ page }) => {
  test.setTimeout(180_000);
  await loadCube(page);
  const box = (await canvas(page).boundingBox())!;
  const point = { x: box.x + box.width * 0.7, y: box.y + box.height * 0.6 };
  await page.mouse.move(point.x, point.y);
  await resetView(page);
  const initial = await camera(page);
  const zoomed = await wheel(page, point, initial);
  expect(zoomed.distance / initial.distance).toBeCloseTo(0.9, 1);
  expect(zoomed.target).toEqual(initial.target);

  await changeCamera(page, async (dialog) => {
    await dialog.getByRole("checkbox", { name: "Reverse mouse zoom" }).check();
  });
  await resetView(page);
  const reverseBefore = await camera(page);
  const reversed = await wheel(page, point, reverseBefore);
  expect(reversed.distance / reverseBefore.distance).toBeCloseTo(1.1, 1);
  expect(reversed.target).toEqual(reverseBefore.target);

  await changeCamera(page, async (dialog) => {
    await dialog.getByRole("checkbox", { name: "Reverse mouse zoom" }).uncheck();
    await dialog.getByRole("checkbox", { name: "Zoom to mouse position" }).check();
  });
  await page.keyboard.press("ControlOrMeta+1");
  await settled(page);
  await page.mouse.move(point.x, point.y);
  const top = await camera(page);
  await page.mouse.wheel(0, -100);
  await expect.poll(async () => (await camera(page)).distance / top.distance).toBeCloseTo(0.9, 1);
  const toward = await camera(page);
  expect(toward.target[0]).toBeGreaterThan(top.target[0]);
  expect(toward.target[1]).toBeLessThan(top.target[1]);
});

test("Touchpad style orbits with Alt and pans with Shift without buttons", async ({ page }) => {
  test.setTimeout(180_000);
  await loadCube(page);
  await changeCamera(page, async (dialog) => {
    await dialog.getByRole("combobox", { name: "Camera style" }).selectOption({ label: "Touchpad" });
  });
  await resetView(page);
  const before = await camera(page);
  await drag(page, "left", 40);
  expect(angleBetween(offset(before), offset(await camera(page)))).toBeLessThan(0.001);

  const box = (await canvas(page).boundingBox())!;
  const start = { x: box.x + box.width * 0.2, y: box.y + box.height * 0.3 };
  await page.mouse.move(start.x, start.y);
  await page.keyboard.down("Alt");
  await page.mouse.move(start.x + 40, start.y, { steps: 5 });
  await page.keyboard.up("Alt");
  await settled(page);
  const orbited = await camera(page);
  expect(angleBetween(offset(before), offset(orbited))).toBeGreaterThan(0.1);
  expect(orbited.target).toEqual(before.target);

  await resetView(page);
  const panBase = await camera(page);
  await page.mouse.move(start.x, start.y);
  await page.keyboard.down("Shift");
  await page.mouse.move(start.x + 40, start.y + 20, { steps: 5 });
  await page.keyboard.up("Shift");
  await settled(page);
  const panned = await camera(page);
  expect(panned.target).not.toEqual(panBase.target);
  expect(sameDirection(offset(panBase), offset(panned))).toBe(true);
});

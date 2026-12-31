import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import { fixture, fitObjects, poll, viewport } from "./measureFixture";
import { project } from "./cameraProjection";
import { pixel } from "./pixels";

async function openMenu(page: Page) {
  await page.getByRole("toolbar", { name: "Canvas toolbar" }).getByRole("button", { name: "View menu" }).click();
  return page.getByRole("menu", { name: "View menu" });
}

test("View menu rows toggle the viewport state", async ({ page }) => {
  page.setDefaultTimeout(20_000);
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "section-pixels.3mf", new Uint8Array(fixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await fitObjects(page);
  const menu = await openMenu(page);
  const labels = ["3D Navigator", "Zoom button", "Axes", "Gridlines", "Focus mode", "Center of mass"];
  for (const label of labels) await expect(menu.getByRole("menuitemcheckbox", { name: label })).toBeVisible();
  const item = (label: string) => menu.getByRole("menuitemcheckbox", { name: label });
  // AppConfig.cpp:416-425 defaults: axes true, labels false, overhang false; GUI_App navigator/zoom/gridlines true.
  const defaults: [string, string][] = [
    ["3D Navigator", "true"],
    ["Zoom button", "true"],
    ["Axes", "true"],
    ["Gridlines", "true"],
    ["Focus mode", "false"],
    ["Center of mass", "false"],
  ];
  for (const [label, checked] of defaults) await expect(item(label)).toHaveAttribute("aria-checked", checked);
  for (const [label, checked] of defaults) {
    await item(label).click();
    await expect(item(label)).toHaveAttribute("aria-checked", checked === "true" ? "false" : "true");
    await item(label).click();
    await expect(item(label)).toHaveAttribute("aria-checked", checked);
  }
  await item("3D Navigator").click();
  await expect(page.locator(".view-cube")).toHaveCount(0);
  await item("3D Navigator").click();
  await expect(page.locator(".view-cube")).toHaveCount(2);
});

test("Zoom button fits the bed with no selection and the selection when one is selected", async ({ page }) => {
  await openApp(page);
  await importAppFixture(page, "section-pixels.3mf", new Uint8Array(fixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await fitObjects(page);
  const toolbar = page.getByRole("toolbar", { name: "Canvas toolbar" });
  const zoom = toolbar.getByRole("button", { name: "Fit camera to scene or selected object." });
  await expect(zoom).toHaveAttribute("title", "Fit camera to scene or selected object.");
  await page.keyboard.press("Escape");
  await page.mouse.click(10, 10);
  await zoom.click();
  await poll(async () => viewport(page).getAttribute("data-drawing")).toBe(null);
  const bedTarget = JSON.parse((await viewport(page).getAttribute("data-camera"))!).target as number[];
  await page.getByTestId("object-list").locator('[data-object-id="3"]').click();
  await zoom.click();
  await poll(async () => viewport(page).getAttribute("data-drawing")).toBe(null);
  const selectedTarget = JSON.parse((await viewport(page).getAttribute("data-camera"))!).target as number[];
  expect(Math.abs(selectedTarget[0] - 140)).toBeLessThan(12);
  expect(Math.abs(selectedTarget[1] - 110)).toBeLessThan(12);
  expect(Math.abs(selectedTarget[0] - bedTarget[0]) + Math.abs(selectedTarget[1] - bedTarget[1])).toBeGreaterThan(1);
});

async function fitPlate(page: Page) {
  await page.getByRole("button", { name: "Fit camera to scene or selected object." }).click();
  await poll(async () => viewport(page).getAttribute("data-drawing")).toBe(null);
}
async function bedSquare(page: Page, point: [number, number, number]) {
  const [cx, cy] = await project(page, point);
  const out: string[] = [];
  for (let dy = -2; dy <= 2; dy++) for (let dx = -2; dx <= 2; dx++) out.push(await pixel(page, [cx + dx, cy + dy]));
  return out;
}

test("View menu switches survive a reload and the view still follows", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "section-pixels.3mf", new Uint8Array(fixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await fitObjects(page);
  await fitPlate(page);
  const before = await bedSquare(page, [150, 105, 0]);
  let menu = await openMenu(page);
  await menu.getByRole("menuitemcheckbox", { name: "Gridlines" }).click();
  await menu.getByRole("menuitemcheckbox", { name: "Axes" }).click();
  await expect(menu.getByRole("menuitemcheckbox", { name: "Gridlines" })).toHaveAttribute("aria-checked", "false");
  await expect(menu.getByRole("menuitemcheckbox", { name: "Axes" })).toHaveAttribute("aria-checked", "false");
  const afterOff = await bedSquare(page, [150, 105, 0]);
  expect(afterOff).not.toEqual(before);
  await page.reload();
  await openApp(page);
  await importAppFixture(page, "section-pixels.3mf", new Uint8Array(fixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await fitObjects(page);
  await fitPlate(page);
  menu = await openMenu(page);
  await expect(menu.getByRole("menuitemcheckbox", { name: "Gridlines" })).toHaveAttribute("aria-checked", "false");
  await expect(menu.getByRole("menuitemcheckbox", { name: "Axes" })).toHaveAttribute("aria-checked", "false");
  expect(await bedSquare(page, [150, 105, 0])).toEqual(afterOff);
  await menu.getByRole("menuitemcheckbox", { name: "Gridlines" }).click();
  expect(await bedSquare(page, [150, 105, 0])).toEqual(before);
});

test("Gridlines switch changes one grid-line pixel and leaves the neighbour unchanged", async ({ page }) => {
  await openApp(page);
  await importAppFixture(page, "section-pixels.3mf", new Uint8Array(fixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await fitObjects(page);
  await fitPlate(page);
  const onLine = await bedSquare(page, [150, 105, 0]);
  const next = await bedSquare(page, [155, 105, 0]);
  const menu = await openMenu(page);
  await menu.getByRole("menuitemcheckbox", { name: "Gridlines" }).click();
  expect(await bedSquare(page, [150, 105, 0])).not.toEqual(onLine);
  expect(await bedSquare(page, [155, 105, 0])).toEqual(next);
});

test("Axes show the world origin on plate one and stay there after Add plate", async ({ page }) => {
  page.setDefaultTimeout(20_000);
  await openApp(page);
  await importAppFixture(page, "section-pixels.3mf", new Uint8Array(fixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await fitObjects(page);
  await fitPlate(page);
  const axis = await bedSquare(page, [10, 0, 0]);
  const menu = await openMenu(page);
  await menu.getByRole("menuitemcheckbox", { name: "Axes" }).click();
  expect(await bedSquare(page, [10, 0, 0])).not.toEqual(axis);
  await menu.getByRole("menuitemcheckbox", { name: "Axes" }).click();
  expect(await bedSquare(page, [10, 0, 0])).toEqual(axis);
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Add plate", exact: true }).click();
  await poll(async () => viewport(page).getAttribute("data-drawing")).toBe(null);
  await page.getByRole("button", { name: "Fit camera to scene or selected object." }).click();
  await poll(async () => viewport(page).getAttribute("data-drawing")).toBe(null);
  const isAxis = (square: string[]) =>
    square.some((p) => {
      const [r, g, b] = p.split(",").map(Number);
      return r > 180 && g < 120 && b < 150;
    });
  expect(isAxis(await bedSquare(page, [10, 0, 0]))).toBe(true);
  expect(isAxis(await bedSquare(page, [274, 0, 0]))).toBe(false);
});

async function openWithObjects(page: Page) {
  page.setDefaultTimeout(20_000);
  await openApp(page);
  await importAppFixture(page, "section-pixels.3mf", new Uint8Array(fixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
}

test("A click outside closes the View menu", async ({ page }) => {
  await openWithObjects(page);
  const menu = await openMenu(page);
  await expect(menu).toBeVisible();
  const box = (await viewport(page).locator("canvas").boundingBox())!;
  await page.mouse.click(box.x + box.width - 40, box.y + box.height / 2);
  await expect(menu).toHaveCount(0);
});

test("Escape closes the View menu before the open tool", async ({ page }) => {
  await openWithObjects(page);
  await page.getByTestId("object-list").locator('[data-object-id="3"]').click();
  const move = page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Move", exact: true });
  await move.click();
  await expect(move).toHaveAttribute("aria-pressed", "true");
  const menu = await openMenu(page);
  await page.keyboard.press("Escape");
  await expect(menu).toHaveCount(0);
  await expect(move).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("Escape");
  await expect(move).toHaveAttribute("aria-pressed", "false");
});

for (const [width, height] of [
  [1568, 900],
  [1024, 768],
  [320, 640],
] as const)
  test(`The View menu fits a window of ${width} px`, async ({ page }) => {
    page.setDefaultTimeout(20_000);
    await page.setViewportSize({ width, height });
    await openApp(page);
    const menu = await openMenu(page);
    const box = (await menu.boundingBox())!;
    expect(box.x).toBeGreaterThanOrEqual(0);
    expect(box.y).toBeGreaterThanOrEqual(0);
    expect(box.x + box.width).toBeLessThanOrEqual(width);
    expect(box.y + box.height).toBeLessThanOrEqual(height);
    for (const name of ["3D Navigator", "Center of mass"]) {
      const row = menu.getByRole("menuitemcheckbox", { name, exact: true });
      const before = await row.getAttribute("aria-checked");
      await row.click();
      await expect(row).toHaveAttribute("aria-checked", before === "true" ? "false" : "true");
    }
  });

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { project, setView } from "./groupTransformPointer";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import { fixture as sectionFixture, poll, viewport } from "./measureFixture";
import { pixel } from "./pixels";

const root = fileURLToPath(new URL("../../", import.meta.url));
const cubeFixture = readFileSync(`${root}tests/parity/orca_cli_ender3.3mf`);
const positionZ = (page: Page) => page.getByRole("textbox", { name: "Position Z", exact: true });

async function setZ(page: Page, value: string) {
  await positionZ(page).fill(value);
  await positionZ(page).press("Enter");
}

async function whiteAt(page: Page, point: [number, number]) {
  const rgb = (await pixel(page, point)).split(",").map(Number);
  return rgb.every((value) => value >= 200);
}

async function topPlate(page: Page, objects: number) {
  await poll(async () => (await uiProbe(page)).objects.length).toBe(objects);
  await page.getByRole("button", { name: "Fit to plate" }).click();
  await poll(async () => viewport(page).getAttribute("data-drawing")).toBe(null);
  await setView(page, "Top");
}

test("a cube sunk below the bed draws the white sinking contour at the bed plane", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  await importAppFixture(page, "cube10.3mf", new Uint8Array(cubeFixture));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(1);
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  await topPlate(page, 1);
  const at = await project(page, [104.85, 110.0, 0.015]);
  expect(await whiteAt(page, at), "cube standing on the bed has no contour").toBe(false);
  await setZ(page, "-3");
  await poll(async () => positionZ(page).inputValue()).toBe("-3.00");
  await expect.poll(() => whiteAt(page, at), "contour point is white").toBe(true);
  const beside = (await pixel(page, [at[0] + 5, at[1]])).split(",").map(Number);
  expect(
    beside.some((value) => value >= 200),
    "5 px beside the contour is not white",
  ).toBe(false);
});

test("two parts: only the sinking part has a line, a part completely below none", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  await importAppFixture(page, "section-pixels.3mf", new Uint8Array(sectionFixture()));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(2);
  await page.getByTestId("object-list").getByRole("treeitem").nth(2).click();
  await topPlate(page, 2);
  await setZ(page, "-3");
  await poll(async () => positionZ(page).inputValue()).toBe("-3.00");
  const sinking = await project(page, [134.85, 110.0, 0.015]);
  const standing = await project(page, [104.85, 110.0, 0.015]);
  await expect.poll(() => whiteAt(page, sinking), "sunk cube contour").toBe(true);
  expect(await whiteAt(page, standing), "standing part has no contour").toBe(false);
  await setZ(page, "-20");
  await poll(async () => positionZ(page).inputValue()).toBe("-20.00");
  await expect.poll(() => whiteAt(page, sinking), "part fully below the bed has no line").toBe(false);
});

test("dragging a sunk part in X moves its contour before the button is released", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  await importAppFixture(page, "cube10.3mf", new Uint8Array(cubeFixture));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(1);
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  await topPlate(page, 1);
  await setZ(page, "-3");
  await poll(async () => positionZ(page).inputValue()).toBe("-3.00");
  const start = await project(page, [110.0, 110.0, 2.0]);
  const end = await project(page, [130.0, 110.0, 2.0]);
  const box = (await viewport(page).locator("canvas").boundingBox())!;
  await page.mouse.move(box.x + start[0], box.y + start[1]);
  await page.mouse.down();
  await page.mouse.move(box.x + end[0], box.y + end[1], { steps: 10 });
  await poll(async () => viewport(page).getAttribute("data-drawing")).toBe(null);
  const oldPoint = await project(page, [104.85, 110.0, 0.015]);
  const newPoint = await project(page, [124.85, 110.0, 0.015]);
  const moved = await whiteAt(page, newPoint);
  const old = await whiteAt(page, oldPoint);
  await page.screenshot({ path: test.info().outputPath("contour-drag.png") });
  await page.mouse.up();
  expect(moved, "line at the dragged position before release").toBe(true);
  expect(old, "old position has no line before release").toBe(false);
});

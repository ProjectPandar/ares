import { fileURLToPath } from "node:url";
import { mkdirSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";
import { openProject } from "./phoneProject";
import { gesture, hold, misfits } from "./touch";

const DIR = fileURLToPath(new URL("../../target/web-e2e/long-press/", import.meta.url));

async function rowCenter(page: Page) {
  const row = page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "cube10" }).first();
  const box = (await row.boundingBox())!;
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

async function viewCentre(page: Page) {
  const sidebar = page.getByTestId("sidebar");
  if ((await sidebar.getAttribute("data-open")) === "true")
    await page.getByRole("button", { name: "Settings panel", exact: true }).click();
  await expect(sidebar).toHaveAttribute("data-open", "false");
  const box = (await page.getByTestId("viewport").first().locator("canvas").boundingBox())!;
  return { x: box.x + box.width / 2, y: box.y + box.height / 2, box };
}

const camera = (page: Page) => page.getByTestId("viewport").first().getAttribute("data-camera");

test("long press on an object row opens the object menu", async ({ page }) => {
  mkdirSync(DIR, { recursive: true });
  await openProject(page);
  await hold(page, await rowCenter(page), 900);
  const menu = page.getByRole("menu", { name: "Object menu", exact: true });
  await expect(menu).toBeVisible();
  expect(await misfits(menu)).toEqual([]);
  await page.screenshot({ path: `${DIR}object-row.png` });
  await menu.getByRole("menuitem", { name: "Clone", exact: true }).click();
  await expect(page.getByRole("dialog", { name: "Clone", exact: true })).toBeVisible();
});

test("long press on the cube and on the bed opens their menus", async ({ page }) => {
  mkdirSync(DIR, { recursive: true });
  await openProject(page);
  const { x, y, box } = await viewCentre(page);
  await hold(page, { x, y }, 900);
  const objectMenu = page.getByRole("menu", { name: "Object menu", exact: true });
  await expect(objectMenu).toBeVisible();
  expect(await misfits(objectMenu)).toEqual([]);
  await page.screenshot({ path: `${DIR}cube.png` });
  await page.keyboard.press("Escape");
  await expect(objectMenu).toHaveCount(0);
  await hold(page, { x: box.x + box.width * 0.8, y: box.y + box.height * 0.3 }, 900);
  const bedMenu = page.getByRole("menu", { name: "Default menu", exact: true });
  await expect(bedMenu).toBeVisible();
  await page.screenshot({ path: `${DIR}bed.png` });
});

test("a finger that moves turns the camera and opens no menu", async ({ page }) => {
  await openProject(page);
  const { box } = await viewCentre(page);
  // Beside the cube: on the cube the finger would move the object.
  const at = { x: box.x + box.width * 0.8, y: box.y + box.height * 0.3 };
  const before = await camera(page);
  await gesture(page, [[at], [{ x: at.x - 15, y: at.y }], [{ x: at.x - 40, y: at.y }]], 900);
  expect(await page.getByRole("menu").count()).toBe(0);
  await expect.poll(() => camera(page)).not.toBe(before);
});

test("two resting fingers open no menu", async ({ page }) => {
  await openProject(page);
  const { x, y } = await viewCentre(page);
  await gesture(
    page,
    [
      [
        { x: x - 40, y },
        { x: x + 40, y },
      ],
    ],
    900,
  );
  expect(await page.getByRole("menu").count()).toBe(0);
});

test("long press on the layer slider opens its menu", async ({ page }) => {
  mkdirSync(DIR, { recursive: true });
  await openProject(page);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page.getByTestId("toolpaths-pending")).toHaveCount(0);
  const thumb = page.getByRole("slider", { name: "Top layer", exact: true });
  const box = (await thumb.boundingBox())!;
  await hold(page, { x: box.x + box.width / 2, y: box.y + box.height / 2 }, 900);
  const menu = page.getByRole("menu").first();
  await expect(menu).toBeVisible();
  for (const item of ["Add Pause", "Add Custom G-code", "Jump to layer"])
    await expect(menu.getByRole("menuitem", { name: item, exact: true })).toBeVisible();
  await page.screenshot({ path: `${DIR}layer-slider.png` });
  await menu.getByRole("menuitem", { name: "Jump to layer", exact: true }).click();
  await expect(page.getByRole("dialog", { name: "Jump to layer", exact: true })).toBeVisible();
});

test("long press with Support Painting paints and opens no menu", async ({ page }) => {
  await openProject(page);
  await viewCentre(page);
  await page.getByRole("button", { name: "Settings panel", exact: true }).click();
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "cube10" }).first().click();
  await page.getByRole("button", { name: "Settings panel", exact: true }).click();
  await page
    .getByRole("toolbar", { name: "Gizmos" })
    .getByRole("button", { name: "Support Painting", exact: true })
    .click();
  await expect
    .poll(async () => JSON.parse((await page.getByTestId("viewport").first().getAttribute("data-gizmo")) ?? "{}").mode)
    .toBe("supportPainting");
  const canvas = (await page.getByTestId("viewport").first().locator("canvas").boundingBox())!;
  await hold(page, { x: canvas.x + canvas.width / 2, y: canvas.y + canvas.height / 2 }, 900);
  expect(await page.getByRole("menu").count()).toBe(0);
  await expect
    .poll(async () => {
      const data = JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances")) ?? "{}");
      return (data.probe?.objects ?? []).some((object: { painted?: { support?: boolean } }) => object.painted?.support);
    })
    .toBe(true);
});

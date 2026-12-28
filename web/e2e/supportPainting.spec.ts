// Support Painting (GLGizmoFdmSupports on GLGizmoPainterBase): Fill/Smart Fill, Circle, right-click
// block, Shift erase, overhang filter and Erase all through the saved paint_supports codes.
import { expect, type Page } from "@playwright/test";
import {
  expectNativeSlice,
  fresh,
  openPainted,
  PAINTED,
  saveProject,
  sliceAndExport,
  triangles,
} from "./colourPaintingProject";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

type Point = [number, number];

const supportPanel = (page: Page) => page.getByRole("region", { name: "Support Painting", exact: true });
const supportTool = (page: Page, name: string) =>
  supportPanel(page).getByRole("group", { name: "Tool type", exact: true }).getByRole("button", { name, exact: true });
const viewport = (page: Page) => shownTab(page).getByTestId("viewport");

async function reopenSupport(page: Page) {
  await page
    .getByRole("toolbar", { name: "Gizmos" })
    .getByRole("button", { name: "Support Painting", exact: true })
    .click();
  await expect(supportPanel(page)).toBeVisible();
}

async function openSupport(page: Page) {
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "two-region-prism" }).first().click();
  await reopenSupport(page);
}

/** The projected centres of the base part's top triangles (same corners Color Painting publishes). */
async function topTriangles(page: Page): Promise<Record<2 | 3, Point>> {
  await expect
    .poll(async () => JSON.parse((await viewport(page).getAttribute("data-gizmo")) ?? "{}").mode)
    .toBe("supportPainting");
  const { corners } = JSON.parse((await viewport(page).getAttribute("data-gizmo"))!) as { corners: Point[] };
  const centre = (...indices: number[]): Point =>
    [0, 1].map((axis) => indices.reduce((sum, index) => sum + corners[index][axis], 0) / indices.length) as Point;
  return { 2: centre(7, 4, 5), 3: centre(6, 4, 7) };
}

async function press(page: Page, [x, y]: Point, options: { erase?: boolean; block?: boolean } = {}) {
  const canvas = (await viewport(page).locator("canvas").boundingBox())!;
  if (options.erase) await page.keyboard.down("Shift");
  await page.mouse.click(canvas.x + x, canvas.y + y, { button: options.block ? "right" : "left" });
  if (options.erase) await page.keyboard.up("Shift");
}

const paintedSupport = (painted: number[], code: string) =>
  triangles(PAINTED).map((triangle, index) =>
    painted.includes(index) ? triangle.replace("/>", ` paint_supports="${code}"/>`) : triangle,
  );

const withoutSupport = () => triangles(PAINTED).map((triangle) => triangle.replace(/ paint_supports="[^"]*"/, ""));

const supportPainted = async (page: Page) => {
  const data = JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances")) ?? "{}");
  return (data.probe?.objects ?? []).some((object: { painted?: { support?: boolean } }) => object.painted?.support);
};

async function setSlider(page: Page, label: RegExp, value: string) {
  const slider = supportPanel(page).getByLabel(label);
  await slider.evaluate((element, next) => {
    const field = element as HTMLInputElement;
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(field, next);
    field.dispatchEvent(new Event("input", { bubbles: true }));
    field.dispatchEvent(new Event("change", { bubbles: true }));
  }, value);
}

test("Fill enforces support on the flat top face, right-click blocks it and Erase all clears it, slicing like OrcaSlicer", async ({
  page,
}) => {
  test.setTimeout(600_000);
  const work = fresh("support-painting", "fill");
  await openPainted(page);
  await openSupport(page);
  const top = await topTriangles(page);

  await supportTool(page, "Fill").click();
  await press(page, top[2]);
  await expect.poll(() => supportPainted(page)).toBe(true);
  const saved = `${work}enforced.3mf`;
  await saveProject(page, saved);
  expect(triangles(saved)).toEqual(paintedSupport([2, 3], "4"));
  const capture = `${work}browser.gcode`;
  await sliceAndExport(page, capture);
  expectNativeSlice(capture, saved);

  // The Preview closed the gizmo; reopen Support Painting.
  await reopenSupport(page);
  const blockedTop = await topTriangles(page);
  await supportTool(page, "Fill").click();
  await press(page, blockedTop[2], { block: true });
  await expect.poll(() => supportPainted(page)).toBe(true);
  const blocked = `${work}blocked.3mf`;
  await saveProject(page, blocked);
  expect(triangles(blocked)).toEqual(paintedSupport([2, 3], "8"));

  await supportPanel(page).getByRole("button", { name: "Erase all", exact: true }).click();
  const erased = `${work}erased.3mf`;
  await saveProject(page, erased);
  expect(triangles(erased)).toEqual(withoutSupport());
});

test("Overhang filter blocks top-face painting until disabled and Circle paints splits", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("support-painting", "overhang");
  await openPainted(page);
  await openSupport(page);
  const top = await topTriangles(page);

  const overhangsOnly = supportPanel(page).getByLabel("On highlighted overhangs only", { exact: true });
  await overhangsOnly.check();
  await setSlider(page, /Highlight overhangs/, "30");
  await supportTool(page, "Fill").click();
  await press(page, top[2]);
  await page.waitForTimeout(200);
  const filtered = `${work}filtered.3mf`;
  await saveProject(page, filtered);
  expect(triangles(filtered)).toEqual(withoutSupport());

  await overhangsOnly.uncheck();
  await supportPanel(page).getByRole("button", { name: "Circle", exact: true }).click();
  await press(page, top[2]);
  await expect.poll(() => supportPainted(page)).toBe(true);
  const circle = `${work}circle.3mf`;
  await saveProject(page, circle);
  expect(triangles(circle).some((triangle) => triangle.includes("paint_supports="))).toBe(true);
  const capture = `${work}browser.gcode`;
  await sliceAndExport(page, capture);
  expectNativeSlice(capture, circle);

  await reopenSupport(page);
  await supportPanel(page).getByRole("button", { name: "Erase all", exact: true }).click();
  const erased = `${work}erased.3mf`;
  await saveProject(page, erased);
  expect(triangles(erased)).toEqual(withoutSupport());
});

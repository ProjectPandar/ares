// Support Painting (GLGizmoFdmSupports on GLGizmoPainterBase): Fill/Smart Fill, Circle, right-click
// block, Shift erase, overhang filter and Erase all through the saved paint_supports codes.
import { expect, type Page } from "@playwright/test";
import {
  expectNativeSlice,
  expectPaintChanged,
  fresh,
  openPainted,
  paintStamps,
  PAINTED,
  saveProject,
  sliceAndExport,
  triangles,
} from "./colourPaintingProject";
import { test } from "./failureDiagnostics";
import { pixel, type Point } from "./pixels";
import { shownTab } from "./shownTab";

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

async function drag(page: Page, from: Point, to: Point, options: { block?: boolean } = {}) {
  const canvas = (await viewport(page).locator("canvas").boundingBox())!;
  await page.mouse.move(canvas.x + from[0], canvas.y + from[1]);
  await page.mouse.down({ button: options.block ? "right" : "left" });
  await page.mouse.move(canvas.x + to[0], canvas.y + to[1], { steps: 8 });
  await page.mouse.up({ button: options.block ? "right" : "left" });
}

const leafStates = (text: string): number[] => {
  const codes = [...text].reverse().map((digit) => Number.parseInt(digit, 16));
  const leaves: number[] = [];
  let cursor = 0;
  const node = () => {
    const code = codes[cursor++];
    const splits = code & 3;
    if (splits) {
      for (let child = 0; child <= splits; child += 1) node();
      return;
    }
    const inline = code >> 2;
    if (inline !== 3) {
      leaves.push(inline);
      return;
    }
    const extension = codes[cursor++];
    if (extension === 15) leaves.push(codes[cursor++] + 18);
    else leaves.push(extension + 3);
  };
  while (cursor < codes.length) node();
  return leaves;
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

test("Support Painting paints after the Texture displacement tool was open", async ({ page }) => {
  test.setTimeout(180_000);
  await openPainted(page);
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "two-region-prism" }).first().click();
  await page
    .getByRole("toolbar", { name: "Gizmos" })
    .getByRole("button", { name: "Texture displacement", exact: true })
    .click();
  const relief = page.getByRole("region", { name: "Texture displacement", exact: true });
  await expect(relief).toBeVisible();
  await relief.getByRole("button", { name: "Close", exact: true }).click();
  await expect(relief).toHaveCount(0);
  await openSupport(page);
  const top = await topTriangles(page);
  await supportTool(page, "Circle").click();
  await press(page, top[2]);
  await expect.poll(() => supportPainted(page)).toBe(true);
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

test("A drag with several moves is one undo step, and leaving and re-entering the model leaves no band", async ({
  page,
}) => {
  test.setTimeout(600_000);
  const work = fresh("support-painting", "drag");
  await openPainted(page);
  await openSupport(page);
  const top = await topTriangles(page);
  const midpoint: Point = [(top[2][0] + top[3][0]) / 2, (top[2][1] + top[3][1]) / 2];
  const emptyPixel = await pixel(page, midpoint);

  await supportTool(page, "Circle").click();
  const canvas = (await viewport(page).locator("canvas").boundingBox())!;
  await page.mouse.move(canvas.x + top[2][0], canvas.y + top[2][1]);
  await page.mouse.down();
  await page.mouse.move(canvas.x + top[3][0], canvas.y + top[3][1], { steps: 8 });
  await page.mouse.up();
  await expect.poll(() => supportPainted(page)).toBe(true);
  const dragged = `${work}dragged.3mf`;
  await saveProject(page, dragged);
  expect(triangles(dragged).some((triangle) => triangle.includes("paint_supports="))).toBe(true);

  const beforeUndo = await paintStamps(page);
  await page.keyboard.press("Control+z");
  await expectPaintChanged(page, beforeUndo);
  const undone = `${work}undone.3mf`;
  await saveProject(page, undone);
  expect(triangles(undone)).toEqual(withoutSupport());

  // Leave to the empty corner, return to another triangle: no straight band is bridged over the face.
  await supportTool(page, "Circle").click();
  await page.mouse.move(canvas.x + top[2][0], canvas.y + top[2][1]);
  await page.mouse.down();
  await page.mouse.move(canvas.x + 6, canvas.y + 6, { steps: 5 });
  await page.mouse.move(canvas.x + top[3][0], canvas.y + top[3][1], { steps: 5 });
  await page.mouse.up();
  await expect.poll(() => supportPainted(page)).toBe(true);
  await expect.poll(() => pixel(page, midpoint)).toBe(emptyPixel);
});

test("A right drag saves state 2 everywhere, and a right drag in Color Painting moves the camera without painting", async ({
  page,
}) => {
  test.setTimeout(600_000);
  const work = fresh("support-painting", "right-drag");
  await openPainted(page);
  await openSupport(page);
  const top = await topTriangles(page);
  await supportTool(page, "Circle").click();
  await drag(page, top[2], top[3], { block: true });
  await expect.poll(() => supportPainted(page)).toBe(true);
  const blocked = `${work}blocked.3mf`;
  await saveProject(page, blocked);
  const states = triangles(blocked)
    .flatMap((triangle) => /paint_supports="([^"]+)"/.exec(triangle)?.[1] ?? [])
    .flatMap(leafStates);
  expect(states.length).toBeGreaterThan(0);
  expect(new Set(states.filter((state) => state > 0))).toEqual(new Set([2]));

  // Color Painting: right drag passes through to the camera and paints nothing.
  await openPainted(page);
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "two-region-prism" }).first().click();
  await page
    .getByRole("toolbar", { name: "Gizmos" })
    .getByRole("button", { name: "Color Painting", exact: true })
    .click();
  await expect(page.getByRole("region", { name: "Color Painting", exact: true })).toBeVisible();
  await expect
    .poll(async () => JSON.parse((await viewport(page).getAttribute("data-gizmo")) ?? "{}").mode)
    .toBe("mmuSegmentation");
  const { corners } = JSON.parse((await viewport(page).getAttribute("data-gizmo"))!) as { corners: Point[] };
  const centre = (...indices: number[]): Point =>
    [0, 1].map((axis) => indices.reduce((sum, index) => sum + corners[index][axis], 0) / indices.length) as Point;
  const colorTop = { 2: centre(7, 4, 5), 3: centre(6, 4, 7) };
  const cornersBefore = await viewport(page).getAttribute("data-gizmo");
  await drag(page, colorTop[2], [colorTop[2][0] - 120, colorTop[2][1] + 60], { block: true });
  await expect.poll(() => viewport(page).getAttribute("data-gizmo")).not.toBe(cornersBefore);
  const colourSaved = `${work}colour.3mf`;
  await saveProject(page, colourSaved);
  expect(triangles(colourSaved)).toEqual(triangles(PAINTED));
});

test("Panel tool, radius, angle and check boxes persist across object selection and reopening; only highlight resets", async ({
  page,
}) => {
  test.setTimeout(600_000);
  await openPainted(page);
  await openSupport(page);
  await supportTool(page, "Sphere").click();
  const size = supportPanel(page).locator("label", { hasText: "Brush size" }).locator('input[type="number"]');
  await size.fill("3");
  await size.blur();
  await supportPanel(page).getByLabel("Vertical", { exact: true }).check();
  await setSlider(page, /Highlight overhangs/, "42");

  // Clone the selected object so the object list has a second object to select.
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("menuitem", { name: "Clone Selected", exact: true }).click();
  const clone = page.getByRole("dialog", { name: "Clone" });
  await expect(clone).toBeVisible();
  await clone.getByRole("button", { name: "OK", exact: true }).click();
  const items = page.getByTestId("object-list").getByRole("treeitem");
  await expect(items).toHaveCount(3);
  await items.nth(1).click();
  await expect(supportTool(page, "Sphere")).toHaveAttribute("aria-pressed", "true");
  await expect(size).toHaveValue("3");
  await expect(supportPanel(page).getByLabel("Vertical", { exact: true })).toBeChecked();
  await expect(supportPanel(page).getByLabel(/Highlight overhangs/)).toHaveValue("42");

  // Closing and reopening preserves the tool values; only the highlight angle resets to the support threshold.
  await supportPanel(page).getByRole("button", { name: "Done", exact: true }).click();
  await reopenSupport(page);
  await expect(supportTool(page, "Sphere")).toHaveAttribute("aria-pressed", "true");
  await expect(size).toHaveValue("3");
  await expect(supportPanel(page).getByLabel("Vertical", { exact: true })).toBeChecked();
  await expect(supportPanel(page).getByLabel(/Highlight overhangs/)).toHaveValue("0");

  // Ctrl+wheel changes radius by 0.2 and smart fill angle by 1.
  const canvas = (await viewport(page).locator("canvas").boundingBox())!;
  await page.mouse.move(canvas.x + canvas.width / 2, canvas.y + canvas.height / 2);
  await page.keyboard.down("Control");
  await page.mouse.wheel(0, -100);
  await page.keyboard.up("Control");
  await expect(size).toHaveValue("3.2");
});

test("Gap Fill Apply recolours a small fragment to its neighbour state under one Gap fill snapshot", async ({
  page,
}) => {
  test.setTimeout(600_000);
  const work = fresh("support-painting", "gap-fill");
  await openPainted(page);
  await openSupport(page);
  const top = await topTriangles(page);
  await supportTool(page, "Circle").click();
  const size = supportPanel(page).locator("label", { hasText: "Brush size" }).locator('input[type="number"]');
  await size.fill("0.4");
  await size.blur();
  await press(page, top[2]);
  await expect.poll(() => supportPainted(page)).toBe(true);
  const small = `${work}small.3mf`;
  await saveProject(page, small);
  const before = triangles(small)
    .flatMap((triangle) => /paint_supports="([^"]+)"/.exec(triangle)?.[1] ?? [])
    .flatMap(leafStates);
  expect(before).toContain(1);

  await supportTool(page, "Gap Fill").click();
  await expect(supportPanel(page).getByLabel(/Gap area/)).toBeVisible();
  await setSlider(page, /Gap area/, "5");
  const beforeGapFill = await paintStamps(page);
  await supportPanel(page).getByRole("button", { name: "Apply", exact: true }).click();
  await expectPaintChanged(page, beforeGapFill);
  const filled = `${work}filled.3mf`;
  await saveProject(page, filled);
  const after = triangles(filled)
    .flatMap((triangle) => /paint_supports="([^"]+)"/.exec(triangle)?.[1] ?? [])
    .flatMap(leafStates);
  expect(after.filter((state) => state > 0)).toEqual([]);

  const beforeGapUndo = await paintStamps(page);
  await page.keyboard.press("Control+z");
  await expectPaintChanged(page, beforeGapUndo);
  const undone = `${work}undone.3mf`;
  await saveProject(page, undone);
  const restored = triangles(undone)
    .flatMap((triangle) => /paint_supports="([^"]+)"/.exec(triangle)?.[1] ?? [])
    .flatMap(leafStates);
  expect(restored).toContain(1);
});

test("Color Painting's Gap Fill control is shared and only applies on Apply", async ({ page }) => {
  test.setTimeout(600_000);
  await openPainted(page);
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "two-region-prism" }).first().click();
  await page
    .getByRole("toolbar", { name: "Gizmos" })
    .getByRole("button", { name: "Color Painting", exact: true })
    .click();
  const colorPanel = page.getByRole("region", { name: "Color Painting", exact: true });
  await expect(colorPanel).toBeVisible();
  const gapFill = colorPanel
    .getByRole("group", { name: "Tool type", exact: true })
    .getByRole("button", { name: "Gap Fill", exact: true });
  await expect(gapFill).toBeEnabled();
  await gapFill.click();
  await expect(colorPanel.getByLabel(/Gap area/)).toBeVisible();
  await expect(colorPanel.getByRole("button", { name: "Apply", exact: true })).toBeVisible();
});

test("Ctrl+wheel changes Gap area in both Color Painting and Support Painting", async ({ page }) => {
  test.setTimeout(600_000);
  await openPainted(page);
  const wheelSteps = async (direction: 1 | -1, count: number) => {
    const canvas = (await viewport(page).locator("canvas").boundingBox())!;
    await page.mouse.move(canvas.x + canvas.width / 2, canvas.y + canvas.height / 2);
    await page.keyboard.down("Control");
    for (let index = 0; index < count; index += 1) await page.mouse.wheel(0, direction * -100);
    await page.keyboard.up("Control");
  };
  const check = async (region: ReturnType<typeof supportPanel>) => {
    const gap = region.getByLabel(/Gap area/);
    await expect(gap).toHaveValue("0");
    await wheelSteps(1, 3);
    await expect(gap).toHaveValue("0.6");
    await expect(region.getByText("0.60", { exact: true })).toBeVisible();
    await wheelSteps(1, 30);
    await expect(gap).toHaveValue("5");
    await expect(region.getByText("5.00", { exact: true })).toBeVisible();
    await wheelSteps(-1, 30);
    await expect(gap).toHaveValue("0");
    await expect(region.getByText("0.00", { exact: true })).toBeVisible();
  };
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "two-region-prism" }).first().click();
  await page
    .getByRole("toolbar", { name: "Gizmos" })
    .getByRole("button", { name: "Color Painting", exact: true })
    .click();
  const colorPanel = page.getByRole("region", { name: "Color Painting", exact: true });
  await expect(colorPanel).toBeVisible();
  await colorPanel
    .getByRole("group", { name: "Tool type", exact: true })
    .getByRole("button", { name: "Gap Fill", exact: true })
    .click();
  await check(colorPanel);
  await colorPanel.getByRole("button", { name: "Shortcuts", exact: true }).hover();
  await expect(colorPanel.getByRole("tooltip")).toContainText("Gap area");
  await colorPanel.getByRole("button", { name: "Done", exact: true }).click();
  await page
    .getByRole("toolbar", { name: "Gizmos" })
    .getByRole("button", { name: "Support Painting", exact: true })
    .click();
  await expect(supportPanel(page)).toBeVisible();
  await supportTool(page, "Gap Fill").click();
  await check(supportPanel(page));
  await supportPanel(page).getByRole("button", { name: "Shortcuts", exact: true }).hover();
  await expect(supportPanel(page).getByRole("tooltip")).toContainText("Gap area");
});

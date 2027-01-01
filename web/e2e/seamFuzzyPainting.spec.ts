// Seam painting (`GLGizmoSeam`) and Paint-on fuzzy skin (`GLGizmoFuzzySkin`): tools, button states,
// warning link, settings persistence and one undo row while the tool is open.
import { readFileSync } from "node:fs";
import { strFromU8, unzipSync } from "fflate";
import { expect, type Page } from "@playwright/test";
import { expectPaintChanged, fresh, openPainted, paintStamps, saveProject, triangles } from "./colourPaintingProject";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

type Point = [number, number];
const viewport = (page: Page) => shownTab(page).getByTestId("viewport");
const toolbar = (page: Page) => page.getByRole("toolbar", { name: "Gizmos" });

async function openTool(page: Page, name: string, region: string) {
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "two-region-prism" }).first().click();
  await toolbar(page).getByRole("button", { name, exact: true }).click();
  await expect(page.getByRole("region", { name: region, exact: true })).toBeVisible();
}

async function painted(page: Page, channel: "seam" | "fuzzy") {
  const data = JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances")) ?? "{}");
  return (data.probe?.objects ?? []).some((object: { painted?: Record<string, boolean> }) => object.painted?.[channel]);
}

async function topTriangles(page: Page, mode: string): Promise<Record<2 | 3, Point>> {
  await expect.poll(async () => JSON.parse((await viewport(page).getAttribute("data-gizmo")) ?? "{}").mode).toBe(mode);
  const { corners } = JSON.parse((await viewport(page).getAttribute("data-gizmo"))!) as { corners: Point[] };
  const centre = (...indices: number[]): Point =>
    [0, 1].map((axis) => indices.reduce((sum, index) => sum + corners[index][axis], 0) / indices.length) as Point;
  return { 2: centre(7, 4, 5), 3: centre(6, 4, 7) };
}

async function press(page: Page, [x, y]: Point, options: { block?: boolean; erase?: boolean } = {}) {
  const canvas = (await viewport(page).locator("canvas").boundingBox())!;
  if (options.erase) await page.keyboard.down("Shift");
  await page.mouse.click(canvas.x + x, canvas.y + y, { button: options.block ? "right" : "left" });
  if (options.erase) await page.keyboard.up("Shift");
}

const attributeValues = (path: string, attribute: string) =>
  triangles(path)
    .flatMap((triangle) => new RegExp(`${attribute}="([^"]+)"`).exec(triangle)?.[1] ?? [])
    .join("");
const seamValues = (path: string) => attributeValues(path, "paint_seam");
const fuzzyValues = (path: string) => attributeValues(path, "paint_fuzzy_skin");

async function setRange(page: Page, label: RegExp, value: string) {
  const slider = page.getByLabel(label);
  await slider.evaluate((element, next) => {
    const field = element as HTMLInputElement;
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(field, next);
    field.dispatchEvent(new Event("input", { bubbles: true }));
    field.dispatchEvent(new Event("change", { bubbles: true }));
  }, value);
}

test("Seam painting enforces/blocks/erases, keeps settings and collapses undo rows on leave", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("seam-fuzzy", "seam");
  await openPainted(page);
  await openTool(page, "Seam painting", "Seam painting");
  const panel = page.getByRole("region", { name: "Seam painting", exact: true });
  const tools = panel.getByRole("group", { name: "Tool type", exact: true });
  await expect(tools.getByRole("button")).toHaveCount(2);
  await expect(tools.getByRole("button", { name: "Circle", exact: true })).toHaveAttribute("aria-pressed", "true");
  const size = panel.locator('input[type="range"]');
  await expect(size).toHaveAttribute("min", "0.05");
  await expect(size).toHaveAttribute("max", "8");
  const original = `${work}original.3mf`;
  await saveProject(page, original);
  const top = await topTriangles(page, "seamPainting");
  await press(page, top[2]);
  await expect.poll(() => painted(page, "seam")).toBe(true);
  const enforced = `${work}enforced.3mf`;
  await saveProject(page, enforced);
  expect(seamValues(enforced)).toContain("4");
  const beforeBlock = await paintStamps(page);
  await press(page, top[3], { block: true });
  await expectPaintChanged(page, beforeBlock);
  const blocked = `${work}blocked.3mf`;
  await saveProject(page, blocked);
  expect(seamValues(blocked)).toContain("4");
  expect(seamValues(blocked)).toContain("8");
  // Three strokes (enforce, block, erase) with one undo inside the tool, then a fourth stroke.
  const beforeErase = await paintStamps(page);
  await press(page, top[2], { erase: true });
  await expectPaintChanged(page, beforeErase);
  const beforeUndo = await paintStamps(page);
  await page.keyboard.press("Control+z");
  await expectPaintChanged(page, beforeUndo);
  const beforeSecondErase = await paintStamps(page);
  await press(page, top[2], { erase: true });
  await expectPaintChanged(page, beforeSecondErase);
  const three = `${work}three.3mf`;
  await saveProject(page, three);
  const beforeTwoUndo = await paintStamps(page);
  await page.keyboard.press("Control+z");
  await expectPaintChanged(page, beforeTwoUndo);
  const two = `${work}two.3mf`;
  await saveProject(page, two);
  expect(seamValues(two)).not.toEqual(seamValues(three));
  await tools.getByRole("button", { name: "Sphere", exact: true }).click();
  await panel.locator('input[type="number"]').fill("2.5");
  await panel.getByLabel("Vertical", { exact: true }).check();
  await panel.getByRole("button", { name: "Done", exact: true }).click();
  await expect(panel).toBeHidden();
  const beforeDoneUndo = await paintStamps(page);
  await page.keyboard.press("Control+z");
  await expectPaintChanged(page, beforeDoneUndo);
  const undone = `${work}undone.3mf`;
  await saveProject(page, undone);
  expect(triangles(undone)).toEqual(triangles(original));
  const beforeRedo = await paintStamps(page);
  await page.keyboard.press("Control+y");
  await expectPaintChanged(page, beforeRedo);
  const redone = `${work}redone.3mf`;
  await saveProject(page, redone);
  expect(seamValues(redone)).toEqual(seamValues(two));
  await toolbar(page).getByRole("button", { name: "Seam painting", exact: true }).click();
  await expect(panel).toBeVisible();
  await expect(tools.getByRole("button", { name: "Sphere", exact: true })).toHaveAttribute("aria-pressed", "true");
  await expect(panel.locator('input[type="number"]')).toHaveValue("2.5");
  await expect(panel.getByLabel("Vertical", { exact: true })).toBeChecked();
});

test("Paint-on fuzzy skin paints Circle/Triangle/Fill, right erases, warning link sets object override, settings persist", async ({
  page,
}) => {
  test.setTimeout(600_000);
  const work = fresh("seam-fuzzy", "fuzzy");
  await openPainted(page);
  await openTool(page, "Paint-on fuzzy skin", "Paint-on fuzzy skin");
  const panel = page.getByRole("region", { name: "Paint-on fuzzy skin", exact: true });
  const tools = panel.getByRole("group", { name: "Tool type", exact: true });
  await expect(tools.getByRole("button")).toHaveCount(4);
  const warning = panel.getByText("Warning: Fuzzy skin is disabled, painted fuzzy skin will not take effect!");
  await expect(warning).toBeVisible();
  await panel.getByRole("button", { name: "Enable painted fuzzy skin for this object", exact: true }).click();
  await expect(warning).toBeHidden();
  const original = `${work}original.3mf`;
  await saveProject(page, original);
  const entries = unzipSync(readFileSync(original));
  expect(strFromU8(entries["Metadata/model_settings.config"])).toMatch(/key="fuzzy_skin"[^>]*value="none"/);
  const top = await topTriangles(page, "fuzzyPainting");
  await press(page, top[2]);
  await expect.poll(() => painted(page, "fuzzy")).toBe(true);
  const left = `${work}left.3mf`;
  await saveProject(page, left);
  expect(fuzzyValues(left)).toContain("4");
  await press(page, top[2], { block: true });
  await expect.poll(() => painted(page, "fuzzy")).toBe(false);
  const erased = `${work}erased.3mf`;
  await saveProject(page, erased);
  expect(fuzzyValues(erased)).toBe("");
  await tools.getByRole("button", { name: "Triangle", exact: true }).click();
  await press(page, top[2]);
  await expect.poll(() => painted(page, "fuzzy")).toBe(true);
  await tools.getByRole("button", { name: "Fill", exact: true }).click();
  await setRange(page, /Smart fill angle/, "50");
  await press(page, top[3]);
  await expect.poll(() => painted(page, "fuzzy")).toBe(true);
  const filled = `${work}filled.3mf`;
  await saveProject(page, filled);
  expect(fuzzyValues(filled).length).toBeGreaterThan(0);
  await panel.getByRole("button", { name: "Done", exact: true }).click();
  await expect(panel).toBeHidden();
  await toolbar(page).getByRole("button", { name: "Paint-on fuzzy skin", exact: true }).click();
  await expect(panel).toBeVisible();
  await expect(tools.getByRole("button", { name: "Fill", exact: true })).toHaveAttribute("aria-pressed", "true");
  await expect(panel.getByLabel(/Smart fill angle/)).toHaveValue("50");
});

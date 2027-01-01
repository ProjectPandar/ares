// The original ends a painting stroke inside its mouse event (GLGizmoPainterBase.cpp:603-860): whatever the user does
// next finds the stroke in the model, also while the engine still works on it.
import { expect, type Page } from "@playwright/test";
import {
  action,
  expectNativeSlice,
  fresh,
  openPainted,
  openRemap,
  PAINTED,
  panel,
  saveProject,
  status,
  triangles,
} from "./colourPaintingProject";
import { test } from "./failureDiagnostics";
import { heldReplies, holdReplies, installReplyHold, releaseReplies } from "./replyHold";
import { shownTab } from "./shownTab";

const viewport = (page: Page) => shownTab(page).getByTestId("viewport");

/** Clicks a top triangle of the prism with the open painting tool and keeps the engine's answer back. */
async function strokeOnItsWay(page: Page, tool: string) {
  const gizmo = async () =>
    JSON.parse((await viewport(page).getAttribute("data-gizmo")) ?? "{}") as { mode?: string; corners: number[][] };
  await expect.poll(async () => (await gizmo()).mode).toBe(tool);
  const { corners } = await gizmo();
  const [x, y] = [0, 1].map((axis) => [7, 4, 5].reduce((sum, index) => sum + corners[index][axis], 0) / 3);
  const canvas = (await viewport(page).locator("canvas").boundingBox())!;
  await holdReplies(page);
  await page.mouse.click(canvas.x + x, canvas.y + y);
  await expect.poll(() => heldReplies(page)).toBe(1);
}

const paintWithFilament2 = (page: Page) =>
  panel(page)
    .getByRole("group", { name: "Filaments", exact: true })
    .getByRole("button", { name: "Filament 2", exact: true })
    .click();

test("Save right after a stroke keeps the stroke", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("stroke-then-save", "save");
  await page.addInitScript(installReplyHold, "platerPaintStep");
  await openPainted(page);
  await openRemap(page);
  await paintWithFilament2(page);
  await strokeOnItsWay(page, "mmuSegmentation");
  await saveProject(page, `${work}early.3mf`);
  await releaseReplies(page);
  await saveProject(page, `${work}settled.3mf`);
  expect(triangles(`${work}early.3mf`)).not.toEqual(triangles(PAINTED));
  expect(triangles(`${work}early.3mf`)).toEqual(triangles(`${work}settled.3mf`));
});

test("Slice right after a stroke slices the painted model", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("stroke-then-save", "slice");
  await page.addInitScript(installReplyHold, "platerPaintStep");
  await openPainted(page);
  await openRemap(page);
  await paintWithFilament2(page);
  await strokeOnItsWay(page, "mmuSegmentation");
  await action(page, "Slice plate").click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 240_000 });
  const [download] = await Promise.all([page.waitForEvent("download"), action(page, "Export G-code file").click()]);
  await download.saveAs(`${work}early.gcode`);
  await releaseReplies(page);
  await saveProject(page, `${work}saved.3mf`);
  expect(triangles(`${work}saved.3mf`)).not.toEqual(triangles(PAINTED));
  expectNativeSlice(`${work}early.gcode`, `${work}saved.3mf`);
});

test("Closing Support Painting right after a stroke keeps the stroke", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("stroke-then-save", "close");
  await page.addInitScript(installReplyHold, "platerPaintStep");
  await openPainted(page);
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "two-region-prism" }).first().click();
  await page
    .getByRole("toolbar", { name: "Gizmos" })
    .getByRole("button", { name: "Support Painting", exact: true })
    .click();
  await strokeOnItsWay(page, "supportPainting");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("region", { name: "Support Painting", exact: true })).toHaveCount(0);
  await releaseReplies(page);
  await saveProject(page, `${work}saved.3mf`);
  const supports = (path: string) => triangles(path).filter((triangle) => triangle.includes("paint_supports")).length;
  expect(supports(`${work}saved.3mf`)).toBeGreaterThan(supports(PAINTED));
});

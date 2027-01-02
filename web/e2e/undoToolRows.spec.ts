// Painting tool undo rows: every stroke is one undo step while the tool is open, and leaving the
// tool collapses the row to the first action snapshot (`UndoRedo.cpp:983-1007`,
// `Plater.cpp:15365-15373`, `GLGizmosManager.cpp:1479-1499`).
import { expect, type Page } from "@playwright/test";
import { fresh, openPainted, openRemap, saveProject, triangles } from "./colourPaintingProject";
import { test } from "./failureDiagnostics";
import { heldReplies, holdReplies, installReplyHold, releaseReplies } from "./replyHold";
import { shownTab } from "./shownTab";

type Point = [number, number];
const panel = (page: Page) => page.getByRole("region", { name: "Color Painting", exact: true });
const viewport = (page: Page) => shownTab(page).getByTestId("viewport");
const gizmoButton = (page: Page) =>
  page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Color Painting", exact: true });

async function topTriangles(page: Page): Promise<Record<2 | 3, Point>> {
  await expect
    .poll(async () => JSON.parse((await viewport(page).getAttribute("data-gizmo")) ?? "{}").mode)
    .toBe("mmuSegmentation");
  const { corners } = JSON.parse((await viewport(page).getAttribute("data-gizmo"))!) as { corners: Point[] };
  const centre = (...indices: number[]): Point =>
    [0, 1].map((axis) => indices.reduce((sum, index) => sum + corners[index][axis], 0) / indices.length) as Point;
  return { 2: centre(7, 4, 5), 3: centre(6, 4, 7) };
}

async function press(page: Page, [x, y]: Point, erase = false) {
  const canvas = (await viewport(page).locator("canvas").boundingBox())!;
  if (erase) await page.keyboard.down("Shift");
  await page.mouse.click(canvas.x + x, canvas.y + y);
  if (erase) await page.keyboard.up("Shift");
}

const savedTriangles = (path: string) => triangles(path);

test("Undo inside a painting tool removes one stroke; closing collapses the row to one step; redo restores it", async ({
  page,
}) => {
  test.setTimeout(600_000);
  const work = fresh("undo-tool-rows", "colour");
  await openPainted(page);
  await openRemap(page);
  const top = await topTriangles(page);
  await saveProject(page, `${work}original.3mf`);
  const original = savedTriangles(`${work}original.3mf`);

  await panel(page)
    .getByRole("group", { name: "Filaments", exact: true })
    .getByRole("button", { name: "Filament 2", exact: true })
    .click();
  await press(page, top[2]);
  await press(page, top[3]);
  await press(page, top[2], true);
  const three = `${work}three.3mf`;
  await saveProject(page, three);

  // One undo inside the tool removes only the last stroke.
  await page.keyboard.press("Control+z");
  const two = `${work}two.3mf`;
  await expect
    .poll(async () => {
      await saveProject(page, two);
      return JSON.stringify(savedTriangles(two));
    })
    .not.toBe(JSON.stringify(savedTriangles(three)));
  expect(savedTriangles(two)).not.toEqual(original);

  // Leaving the tool keeps the first action snapshot of the row and drops the rest. The next undo
  // therefore removes the two remaining strokes at once and opens the painting tool again.
  await gizmoButton(page).click();
  await expect(panel(page)).toBeHidden();
  await page.keyboard.press("Control+z");
  await expect(panel(page)).toBeVisible();
  const undone = `${work}undone.3mf`;
  await expect
    .poll(async () => {
      await saveProject(page, undone);
      return JSON.stringify(savedTriangles(undone));
    })
    .toBe(JSON.stringify(original));

  await page.keyboard.press("Control+y");
  await expect(panel(page)).toBeHidden();
  const redone = `${work}redone.3mf`;
  await expect
    .poll(async () => {
      await saveProject(page, redone);
      return JSON.stringify(savedTriangles(redone));
    })
    .toBe(JSON.stringify(savedTriangles(two)));
});

test("A click elsewhere while a stroke is being applied adds no undo step", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("undo-tool-rows", "late-release");
  await page.addInitScript(installReplyHold, "platerEdit");
  await openPainted(page);
  await openRemap(page);
  const top = await topTriangles(page);
  await saveProject(page, `${work}original.3mf`);
  await panel(page)
    .getByRole("group", { name: "Filaments", exact: true })
    .getByRole("button", { name: "Filament 2", exact: true })
    .click();

  await holdReplies(page);
  await press(page, top[2]);
  await expect.poll(() => heldReplies(page)).toBe(1);
  await page.locator(".titlebar-title").click();
  await releaseReplies(page);

  await page.keyboard.press("Control+z");
  await saveProject(page, `${work}undone.3mf`);
  expect(savedTriangles(`${work}undone.3mf`)).toEqual(savedTriangles(`${work}original.3mf`));
});

test("Undo right after a stroke undoes it although the stroke is still being applied", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("undo-tool-rows", "early-undo");
  await page.addInitScript(installReplyHold, "platerPaintStep");
  await openPainted(page);
  await openRemap(page);
  const top = await topTriangles(page);
  await saveProject(page, `${work}original.3mf`);

  await holdReplies(page);
  await press(page, top[2]);
  await expect.poll(() => heldReplies(page)).toBe(1);
  await page.keyboard.press("Control+z");
  await releaseReplies(page);

  await saveProject(page, `${work}undone.3mf`);
  expect(savedTriangles(`${work}undone.3mf`)).toEqual(savedTriangles(`${work}original.3mf`));
  await expect(panel(page)).toBeVisible();
});

test("Undo past the opening closes the tool", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("undo-tool-rows", "past-opening");
  await openPainted(page);
  await openRemap(page);
  const top = await topTriangles(page);
  await saveProject(page, `${work}original.3mf`);
  const original = savedTriangles(`${work}original.3mf`);
  await press(page, top[2]);
  await page.keyboard.press("Control+z");
  await expect(panel(page)).toBeVisible();
  const first = `${work}first.3mf`;
  await expect
    .poll(async () => {
      await saveProject(page, first);
      return JSON.stringify(savedTriangles(first));
    })
    .toBe(JSON.stringify(original));
  await page.keyboard.press("Control+z");
  await expect(panel(page)).toBeHidden();
  const undone = `${work}undone.3mf`;
  await expect
    .poll(async () => {
      await saveProject(page, undone);
      return JSON.stringify(savedTriangles(undone));
    })
    .toBe(JSON.stringify(original));
});

test("Redo does nothing inside a freshly opened tool", async ({ page }) => {
  test.setTimeout(600_000);
  const work = fresh("undo-tool-rows", "redo");
  await openPainted(page);
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "two-region-prism" }).first().click();
  const rows = () => page.getByTestId("object-list").getByRole("treeitem").count();
  const before = await rows();
  await page.keyboard.press("Control+k");
  const dialog = page.getByRole("dialog", { name: "Clone", exact: true });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect.poll(rows).toBe(before + 1);
  await page.keyboard.press("Control+z");
  await expect.poll(rows).toBe(before);
  await gizmoButton(page).click();
  await expect(panel(page)).toBeVisible();
  await page.keyboard.press("Control+y");
  // The save comes after the key in the engine's queue: a redo would show in it.
  await saveProject(page, `${work}after.3mf`);
  expect(await rows()).toBe(before);
  await expect(panel(page)).toBeVisible();
});

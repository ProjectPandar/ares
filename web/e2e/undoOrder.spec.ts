import { expect, type Page } from "@playwright/test";
import { openPainted, openRemap, panel } from "./colourPaintingProject";
import { test } from "./failureDiagnostics";
import { heldReplies, holdReplies, installReplyHold, releaseReplies } from "./replyHold";
import { shownTab } from "./shownTab";

const repositoryRoot = new URL("../../", import.meta.url).pathname;
const FIXTURE = "tests/parity/custom-gcode-overview/two-plates.3mf";
const rows = (page: Page) => page.getByTestId("object-list").locator(".object-row[data-object-id]");
const fieldX = (page: Page) => page.getByRole("textbox", { name: "Position X", exact: true });

async function open(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${FIXTURE}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
}

async function typeX(page: Page, value: string) {
  await fieldX(page).fill(value);
  await fieldX(page).press("Enter");
  await fieldX(page).blur();
}

async function moveX(page: Page, value: string) {
  await typeX(page, value);
  await expect(fieldX(page)).toHaveValue(`${value}.00`);
}

test("two undos with the first reply held go two moves back and two redos return", async ({ page }) => {
  test.setTimeout(180_000);
  await page.addInitScript(installReplyHold, "platerLoadSnapshot");
  await open(page);
  await moveX(page, "60");
  await moveX(page, "70");
  await moveX(page, "80");
  await holdReplies(page);
  await page.keyboard.press("ControlOrMeta+z");
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(() => heldReplies(page)).toBe(2);
  await releaseReplies(page);
  await expect(fieldX(page)).toHaveValue("60.00");
  await page.keyboard.press("ControlOrMeta+y");
  await page.keyboard.press("ControlOrMeta+y");
  await expect(fieldX(page)).toHaveValue("80.00");
});

test("an edit after a held undo becomes the state that undo and redo step through", async ({ page }) => {
  test.setTimeout(180_000);
  await page.addInitScript(installReplyHold, ["platerLoadSnapshot", "platerEdit"]);
  await open(page);
  await moveX(page, "60");
  await moveX(page, "70");
  await holdReplies(page);
  await page.keyboard.press("ControlOrMeta+z");
  await typeX(page, "80");
  await expect.poll(() => heldReplies(page)).toBe(2);
  await releaseReplies(page);
  await expect(fieldX(page)).toHaveValue("80.00");
  await page.keyboard.press("ControlOrMeta+z");
  await expect(fieldX(page)).toHaveValue("60.00");
  await page.keyboard.press("ControlOrMeta+y");
  await expect(fieldX(page)).toHaveValue("80.00");
  await page.keyboard.press("ControlOrMeta+y");
  await expect(fieldX(page)).toHaveValue("80.00");
});

test("an edit after the held undo of a deletion keeps the restored object", async ({ page }) => {
  test.setTimeout(180_000);
  await page.addInitScript(installReplyHold, ["platerLoadSnapshot", "platerEdit"]);
  await open(page);
  const select = (row: number) => rows(page).nth(row).locator(".object-name").click();
  await select(0);
  await moveX(page, "60");
  await select(1);
  await page.keyboard.press("Delete");
  await expect(rows(page)).toHaveCount(1);
  await select(0);
  await holdReplies(page);
  await page.keyboard.press("ControlOrMeta+z");
  await typeX(page, "80");
  await expect.poll(() => heldReplies(page)).toBe(2);
  await releaseReplies(page);
  await expect(rows(page)).toHaveCount(2);
  await select(0);
  await expect(fieldX(page)).toHaveValue("80.00");
  await page.keyboard.press("ControlOrMeta+z");
  await select(0);
  await expect(fieldX(page)).toHaveValue("60.00");
  await expect(rows(page)).toHaveCount(2);
  await page.keyboard.press("ControlOrMeta+y");
  await select(0);
  await expect(fieldX(page)).toHaveValue("80.00");
});

test("two held undos past the opening of a painting tool close it once", async ({ page }) => {
  test.setTimeout(300_000);
  await page.addInitScript(installReplyHold, "platerLoadSnapshot");
  await openPainted(page);
  await openRemap(page);
  const viewport = shownTab(page).getByTestId("viewport");
  const gizmo = JSON.parse((await viewport.getAttribute("data-gizmo"))!) as { corners: number[][] };
  const [x, y] = [0, 1].map((axis) => [7, 4, 5].reduce((sum, index) => sum + gizmo.corners[index][axis], 0) / 3);
  const canvas = (await viewport.locator("canvas").boundingBox())!;
  await panel(page)
    .getByRole("group", { name: "Filaments", exact: true })
    .getByRole("button", { name: "Filament 2", exact: true })
    .click();
  await page.mouse.click(canvas.x + x, canvas.y + y);
  await holdReplies(page);
  await page.keyboard.press("ControlOrMeta+z");
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(() => heldReplies(page)).toBe(2);
  await releaseReplies(page);
  await expect(panel(page)).toBeHidden();
});

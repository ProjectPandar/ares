import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { heldReplies, holdReplies, installReplyHold } from "./replyHold";
import { shownTab } from "./shownTab";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const FIXTURE = "tests/parity/planar-cut/clone-single.3mf";
const rows = (page: Page) => page.getByTestId("object-list").getByRole("treeitem");
const fieldX = (page: Page) => page.getByRole("textbox", { name: "Position X", exact: true });
const HELD = ["platerEditScene", "platerEdit", "platerLoadSnapshot"];

/** Delivers held replies in FIFO order, letting each task's promise chain finish before the next. */
async function releaseInOrder(page: Page) {
  await page.evaluate(async () => {
    const hold = (globalThis as unknown as { replyHold: { on: boolean; deliveries: (() => void)[] } }).replyHold;
    hold.on = false;
    for (const deliver of hold.deliveries.splice(0)) {
      deliver();
      for (let index = 0; index < 12; index += 1) await Promise.resolve();
    }
  });
}

async function editMenu(page: Page, item: string) {
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("menu", { name: "Edit" }).getByRole("menuitem", { name: item, exact: true }).click();
}

async function translations(page: Page) {
  const probe = JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!) as {
    objects: { instances: { matrix: number[] }[] }[];
  };
  return probe.objects.map(({ instances }) => instances.map(({ matrix }) => [matrix[12], matrix[13], matrix[14]]));
}

async function open(page: Page, errors: string[]) {
  await page.addInitScript(installReplyHold, HELD);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${FIXTURE}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  page.on("pageerror", (error) => errors.push(error.message));
  await rows(page).nth(1).click();
  await editMenu(page, "Copy");
}

test("a move and undo apply in the order of the held paste reply", async ({ page }) => {
  test.setTimeout(180_000);
  const errors: string[] = [];
  await open(page, errors);

  await holdReplies(page);
  await page.keyboard.press("ControlOrMeta+v");
  await expect.poll(() => heldReplies(page)).toBe(1);
  await fieldX(page).fill("60");
  await fieldX(page).press("Enter");
  await fieldX(page).blur();
  await expect.poll(() => heldReplies(page)).toBe(2);
  await releaseInOrder(page);

  await expect.poll(() => translations(page)).toHaveLength(2);
  expect((await translations(page)).flat()).toContainEqual([60, 50, 6]);
  await expect.poll(async () => (await translations(page)).flat()).toContainEqual([60, 50, 6]);
  await editMenu(page, "Undo");
  await expect.poll(async () => (await translations(page)).flat()).toContainEqual([80, 50, 6]);
  await expect.poll(() => translations(page)).toHaveLength(2);
  await editMenu(page, "Redo");
  await expect.poll(async () => (await translations(page)).flat()).toContainEqual([60, 50, 6]);
  await expect.poll(() => translations(page)).toHaveLength(2);
  expect(errors).toEqual([]);
});

test("undo pressed while the paste is on its way leaves one object", async ({ page }) => {
  test.setTimeout(180_000);
  const errors: string[] = [];
  await open(page, errors);

  await holdReplies(page);
  await page.keyboard.press("ControlOrMeta+v");
  await expect.poll(() => heldReplies(page)).toBe(1);
  await editMenu(page, "Undo");
  await expect.poll(() => heldReplies(page)).toBe(2);
  await releaseInOrder(page);

  await expect.poll(() => translations(page)).toHaveLength(1);
  expect(errors).toEqual([]);
});

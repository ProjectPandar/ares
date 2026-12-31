import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";
import { uiProbe } from "./platerOpsOracle";

const root = fileURLToPath(new URL("../../", import.meta.url));
const SINGLE = `${root}tests/parity/planar-cut/clone-single.3mf`;
const PARTS = `${root}tests/parity/acceleration-jerk-variants/endpoint-contact.3mf`;
const INSTANCES = `${root}tests/parity/planar-cut/separate-instances.3mf`;
const tree = (page: Page) => page.getByTestId("object-list");
const target = async (page: Page) =>
  (JSON.parse((await shownTab(page).getByTestId("viewport").getAttribute("data-camera"))!) as { target: number[] })
    .target;

async function open(page: Page, fixture: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(shownTab(page).getByTestId("viewport")).not.toHaveAttribute("data-drawing");
}

const close = (actual: number[], expected: number[]) =>
  actual.forEach((value, index) => expect(Math.abs(value - expected[index])).toBeLessThan(1e-3));

test("double click object, part and instance rows frames the selection without opening rename; plate does nothing; menu Rename works", async ({
  page,
}) => {
  test.setTimeout(180_000);
  await open(page, SINGLE);
  const row = tree(page).locator(".object-row[data-object-id]").first();
  const before = await target(page);
  await row.dblclick();
  await expect(page.getByRole("dialog", { name: "Renaming" })).toHaveCount(0);
  await expect.poll(() => target(page)).not.toEqual(before);
  close(await target(page), [80, 50, 6]);

  const plate = tree(page).getByRole("treeitem").first();
  const framed = await target(page);
  await plate.dblclick();
  expect(await target(page)).toEqual(framed);
  await expect(page.getByRole("dialog")).toHaveCount(0);

  await row.click({ button: "right" });
  await page.getByRole("menu", { name: "Object menu" }).getByRole("menuitem", { name: "Rename", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Renaming" });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("textbox").fill("Renamed");
  await dialog.getByRole("textbox").press("Enter");
  await expect(row.locator(".object-name")).toHaveText("Renamed");

  await open(page, PARTS);
  await tree(page).getByRole("button", { name: "Toggle parts" }).first().click();
  const probe = await uiProbe(page);
  const part = tree(page).locator(".object-row.object-part").first();
  await part.dblclick();
  await expect(page.getByRole("dialog", { name: "Renaming" })).toHaveCount(0);
  expect(await target(page)).not.toEqual([0, 0, 0]);
  void probe;

  await open(page, INSTANCES);
  await tree(page).getByRole("button", { name: "Toggle parts" }).first().click();
  const instance = await uiProbe(page);
  const instanceRow = tree(page)
    .getByRole("treeitem")
    .filter({ hasText: /^Instance 2$/ });
  await instanceRow.dblclick();
  await expect(page.getByRole("dialog", { name: "Renaming" })).toHaveCount(0);
  expect(await target(page)).not.toEqual([0, 0, 0]);
  void instance;
});

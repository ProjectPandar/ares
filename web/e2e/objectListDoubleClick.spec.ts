import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";
import { volumeWorldPoint } from "./cameraProjection";
import { uiProbe } from "./platerOpsOracle";

const root = fileURLToPath(new URL("../../", import.meta.url));
const SINGLE = `${root}tests/parity/planar-cut/clone-single.3mf`;
const TWO = `${root}tests/parity/planar-cut/align-front-two-objects.3mf`;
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

const close = async (page: Page, expected: number[]) =>
  expect
    .poll(async () => {
      const actual = await target(page);
      return actual.every((value, index) => Math.abs(value - expected[index]) < 1e-3);
    })
    .toBe(true);

test("double click object, part and instance rows frames the selection without opening rename; plate does nothing; menu Rename works", async ({
  page,
}) => {
  test.setTimeout(180_000);
  await open(page, SINGLE);
  const row = tree(page).locator(".object-row[data-object-id]").first();
  const before = await target(page);
  await row.locator(".object-name").dblclick();
  await expect(page.getByRole("dialog", { name: "Renaming" })).toHaveCount(0);
  await expect.poll(() => target(page)).not.toEqual(before);
  await expect(row).toHaveAttribute("aria-selected", "true");
  await close(page, [80, 50, 6]);

  const plate = tree(page).getByRole("treeitem").first();
  const framed = await target(page);
  await plate.locator(".object-name").dblclick();
  expect(await target(page)).toEqual(framed);
  await expect(page.getByRole("dialog")).toHaveCount(0);

  await row.click({ button: "right" });
  await page.getByRole("menu", { name: "Object menu" }).getByRole("menuitem", { name: "Rename", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Renaming" });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("textbox").fill("Renamed");
  await dialog.getByRole("textbox").press("Enter");
  await expect(row.locator(".object-name")).toHaveText("Renamed");

  await close(page, [80, 50, 6]);
});

test("double click frames the second of two objects and each part/copy centre", async ({ page }) => {
  test.setTimeout(180_000);
  await open(page, TWO);
  const probe = await uiProbe(page);
  const center = (index: number) =>
    volumeWorldPoint(probe.objects[index].instances[0].matrix, probe.objects[index].volumes[0].matrix);
  const twoObjects = tree(page).locator(".object-row[data-object-id]");
  const indexOf = async (row: Locator) => {
    const id = Number(await row.getAttribute("data-object-id"));
    return probe.objects.findIndex((item) => item.id === id);
  };
  await twoObjects.nth(1).locator(".object-name").dblclick();
  await close(page, center(await indexOf(twoObjects.nth(1))));
  await expect(twoObjects.nth(1)).toHaveAttribute("aria-selected", "true");
  await twoObjects.nth(0).locator(".object-name").dblclick();
  await close(page, center(await indexOf(twoObjects.nth(0))));
  await expect(twoObjects.nth(0)).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("Escape");
  await expect(twoObjects.nth(0)).toHaveAttribute("aria-selected", "false");
  const cleared = await target(page);
  await page.evaluate(() => window.dispatchEvent(new Event("ares:zoom-selection")));
  await expect.poll(() => target(page)).toEqual(cleared);
});

test("double click frames an exact part centre and copy 2 centre", async ({ page }) => {
  test.setTimeout(180_000);
  await open(page, PARTS);
  await tree(page).getByRole("button", { name: "Toggle parts" }).first().click();
  const probe = await uiProbe(page);
  const part = tree(page).locator(".object-row.object-part").first();
  await part.locator(".object-name").dblclick();
  await expect(page.getByRole("dialog", { name: "Renaming" })).toHaveCount(0);
  await close(page, volumeWorldPoint(probe.objects[0].instances[0].matrix, probe.objects[0].volumes[0].matrix));
  await expect(part).toHaveAttribute("aria-selected", "true");
});

test("double click frames the exact copy 2 centre", async ({ page }) => {
  test.setTimeout(180_000);
  await open(page, INSTANCES);
  await tree(page).getByRole("button", { name: "Toggle parts" }).first().click();
  const instance = await uiProbe(page);
  const instanceRow = tree(page)
    .getByRole("treeitem")
    .filter({ hasText: /^Instance 2$/ });
  await instanceRow.locator(".object-name").dblclick();
  await expect(page.getByRole("dialog", { name: "Renaming" })).toHaveCount(0);
  await close(page, volumeWorldPoint(instance.objects[0].instances[1].matrix, instance.objects[0].volumes[0].matrix));
  await expect(instanceRow).toHaveAttribute("aria-selected", "true");
});

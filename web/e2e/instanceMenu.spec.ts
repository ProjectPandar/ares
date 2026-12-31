import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const FIXTURE = "tests/parity/byobject-perobject-multi-copy-brim/combined-brim.3mf";
const list = (page: Page) => page.getByTestId("object-list");
const instanceMenu = (page: Page) => page.getByRole("menu", { name: "Instance menu", exact: true });

async function openInstanceMenu(page: Page) {
  const rows = list(page)
    .locator(".object-row.object-part")
    .filter({ hasText: /^Instance / });
  await rows.first().click({ button: "right" });
  return instanceMenu(page);
}

async function load(page: Page) {
  await openApp(page);
  await importAppFixture(page, "combined-brim.3mf", new Uint8Array(readFileSync(`${repositoryRoot}${FIXTURE}`)));
  const object = list(page).getByRole("treeitem").filter({ hasText: "×2" });
  await object.getByRole("button", { name: "Toggle parts" }).click();
  await expect(list(page).getByRole("treeitem", { name: "Instance 2", exact: true })).toBeVisible();
}

test("Instance row menu has only Set as An Individual Object and separates that copy", async ({ page }) => {
  test.setTimeout(300_000);
  await load(page);
  const menu = await openInstanceMenu(page);
  await expect(menu.getByRole("menuitem")).toHaveText(["Set as An Individual Object"]);
  await expect(menu.getByRole("menuitem", { name: "Set as An Individual Object", exact: true })).toBeEnabled();
  await menu.getByRole("menuitem", { name: "Set as An Individual Object", exact: true }).click();
  await expect(menu).toHaveCount(0);
  await expect
    .poll(async () => (await uiProbe(page)).objects.map(({ instances }) => instances.length))
    .toEqual([1, 1, 1]);
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(async () => (await uiProbe(page)).objects.map(({ instances }) => instances.length)).toEqual([2, 1]);
});

test("several copies of one object show Set as Individual Objects and all become separate objects", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await load(page);
  const rows = list(page)
    .locator(".object-row.object-part")
    .filter({ hasText: /^Instance / });
  await rows.first().click();
  await rows.nth(1).click({ modifiers: ["Control"] });
  const menu = await openInstanceMenu(page);
  await expect(menu.getByRole("menuitem")).toHaveText(["Set as Individual Objects"]);
  await menu.getByRole("menuitem", { name: "Set as Individual Objects", exact: true }).click();
  await expect
    .poll(async () => (await uiProbe(page)).objects.map(({ instances }) => instances.length))
    .toEqual([1, 1, 1]);
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(async () => (await uiProbe(page)).objects.map(({ instances }) => instances.length)).toEqual([2, 1]);
});

test("the object row and the 3D view keep the whole Object menu", async ({ page }) => {
  test.setTimeout(300_000);
  await load(page);
  await list(page).getByRole("treeitem").filter({ hasText: "×2" }).click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu", exact: true });
  await expect(menu).toBeVisible();
  await expect(menu.getByRole("menuitem", { name: "Clone", exact: true })).toBeVisible();
  await expect(instanceMenu(page)).toHaveCount(0);
});

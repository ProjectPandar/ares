// Selection-level Drop and multi-part Auto Drop from the object menu
// (`docs/architecture/2026-12-12-plater-drop.md`, `...-printable-auto-drop.md`).
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";

const fixture = (name: string) =>
  new Uint8Array(readFileSync(fileURLToPath(new URL(`../../tests/parity/planar-cut/${name}`, import.meta.url))));

const rows = (page: Page) => page.getByTestId("object-list").getByRole("treeitem");
const partRows = (page: Page) => page.getByTestId("object-list").locator(".object-row.object-part");
const offsets = async (page: Page) => (await uiProbe(page)).objects.map((object) => object.instances[0].matrix[14]);

test("Multi-object Drop from the object menu moves the selection and undoes once", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  await importAppFixture(page, "drop-two-floating.3mf", fixture("drop-two-floating.3mf"));
  await expect(rows(page)).toHaveCount(3);
  await rows(page).nth(1).click();
  await rows(page)
    .nth(2)
    .click({ modifiers: ["Control"] });
  await rows(page).nth(2).click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu).toBeVisible();
  await expect.poll(() => offsets(page)).toEqual([26, 31]);
  await menu.getByRole("menuitem", { name: "Drop", exact: true }).click();
  await expect(menu).toHaveCount(0);
  await expect.poll(() => offsets(page)).toEqual([6, 11]);
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(() => offsets(page)).toEqual([26, 31]);
  await page.keyboard.press("ControlOrMeta+y");
  await expect.poll(() => offsets(page)).toEqual([6, 11]);
});

test("Part Drop moves only the selected part and undoes once", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  await importAppFixture(page, "drop-parts.3mf", fixture("drop-parts.3mf"));
  await rows(page).nth(1).getByRole("button", { name: "Toggle parts" }).click();
  await expect(partRows(page)).toHaveCount(2);
  const before = (await uiProbe(page)).objects[0].volumes.map((volume) => [...volume.matrix]);
  await partRows(page).nth(0).click();
  await partRows(page).nth(0).click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu).toBeVisible();
  await menu.getByRole("menuitem", { name: "Drop", exact: true }).click();
  await expect(menu).toHaveCount(0);
  await expect
    .poll(async () => {
      const volumes = (await uiProbe(page)).objects[0].volumes;
      return [volumes[0].matrix[14], volumes[1].matrix[14]];
    })
    .not.toEqual([before[0][14], before[1][14]]);
  const after = (await uiProbe(page)).objects[0].volumes.map((volume) => [...volume.matrix]);
  expect(after[1]).toEqual(before[1]);
  expect(after[0][14]).toBeLessThan(before[0][14]);
  await page.keyboard.press("ControlOrMeta+z");
  await expect
    .poll(async () => (await uiProbe(page)).objects[0].volumes.map((volume) => volume.matrix[14]))
    .toEqual([before[0][14], before[1][14]]);
});

test("Auto Drop for several parts sets the object flag without moving and undoes once", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  await importAppFixture(page, "drop-parts.3mf", fixture("drop-parts.3mf"));
  await rows(page).nth(1).getByRole("button", { name: "Toggle parts" }).click();
  await expect(partRows(page)).toHaveCount(2);
  const before = (await uiProbe(page)).objects[0].volumes.map((volume) => volume.matrix[14]);
  await partRows(page).nth(0).click();
  await partRows(page)
    .nth(1)
    .click({ modifiers: ["Control"] });
  await partRows(page).nth(1).click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  const autoDrop = menu.getByRole("menuitemcheckbox", { name: /Auto Drop/ });
  await expect(autoDrop).toHaveAttribute("aria-checked", "false");
  await autoDrop.click();
  await expect(menu).toHaveCount(0);
  await expect.poll(async () => (await uiProbe(page)).objects[0].instances[0].auto_drop).toBe(true);
  expect((await uiProbe(page)).objects[0].volumes.map((volume) => volume.matrix[14])).toEqual(before);
  await partRows(page).nth(1).click({ button: "right" });
  await expect(menu.getByRole("menuitemcheckbox", { name: /Auto Drop/ })).toHaveAttribute("aria-checked", "true");
  await page.keyboard.press("Escape");
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(async () => (await uiProbe(page)).objects[0].instances[0].auto_drop).toBe(false);
  expect((await uiProbe(page)).objects[0].volumes.map((volume) => volume.matrix[14])).toEqual(before);
});

test("Drop is disabled when the selected target is already grounded", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  await importAppFixture(page, "align-front-two-objects.3mf", fixture("align-front-two-objects.3mf"));
  await expect(rows(page)).toHaveCount(3);
  await rows(page).nth(1).click();
  await rows(page).nth(1).click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu).toBeVisible();
  const drop = menu.getByRole("menuitem", { name: "Drop", exact: true });
  await expect(drop).toBeDisabled();
  await page.keyboard.press("Escape");
  await rows(page).nth(1).click();
  await rows(page)
    .nth(2)
    .click({ modifiers: ["Control"] });
  await rows(page).nth(2).click({ button: "right" });
  await expect(menu).toBeVisible();
  await expect(menu.getByRole("menuitem", { name: "Drop", exact: true })).toBeDisabled();
});

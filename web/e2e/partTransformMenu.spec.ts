import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";

const root = fileURLToPath(new URL("../../", import.meta.url));
const TWO = "tests/parity/object-menu-commands/two-objects.3mf";
const PARTS = "tests/parity/replace-3d-file/b-input.3mf";
const list = (page: Page) => page.getByTestId("object-list");
const objectMenu = (page: Page) => page.getByRole("menu", { name: "Object menu", exact: true });
const transform = (page: Page) => page.getByRole("menu", { name: "Transform", exact: true });

async function sizes(page: Page) {
  const probe = await uiProbe(page);
  return probe.objects.map((object) => {
    const m = object.instances[0]!.matrix;
    return Math.hypot(m[0]!, m[1]!, m[2]!);
  });
}

async function openParts(page: Page) {
  const row = list(page).locator(".object-row[data-object-id]").first();
  if ((await list(page).locator(".object-row.object-part").count()) === 0)
    await row.getByRole("button", { name: "Toggle parts" }).click();
  const parts = list(page).locator(".object-row.object-part");
  await expect(parts.first()).toBeVisible();
  return parts;
}

test("Scale to build volume scales two selected objects together and one undo restores them", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "two-objects.3mf", new Uint8Array(readFileSync(`${root}${TWO}`)));
  const rows = list(page).locator(".object-row[data-object-id]");
  await expect(rows).toHaveCount(2);
  await rows.nth(0).click();
  await rows.nth(1).click({ modifiers: ["Control"] });
  const before = await sizes(page);
  const matricesBefore = (await uiProbe(page)).objects.map((object) => object.instances[0]!.matrix);
  await rows.nth(1).click({ button: "right" });
  await objectMenu(page).getByRole("menuitem", { name: "Transform", exact: true }).click();
  const scale = transform(page).getByRole("menuitem", { name: "Scale to build volume", exact: true });
  await expect(scale).toBeEnabled();
  await scale.click();
  await expect.poll(async () => (await sizes(page))[0]! / before[0]!).toBeGreaterThan(1);
  const after = await sizes(page);
  const ratio = after[0]! / before[0]!;
  expect(Math.abs(after[1]! / before[1]! - ratio)).toBeLessThan(1e-3);
  await page.keyboard.press("ControlOrMeta+z");
  await expect
    .poll(async () => (await uiProbe(page)).objects.map((object) => object.instances[0]!.matrix))
    .toEqual(matricesBefore);
});

test("a part's Center sits before Drop and moves only that part; one undo restores it", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "b-input.3mf", new Uint8Array(readFileSync(`${root}${PARTS}`)));
  const parts = await openParts(page);
  const before = await uiProbe(page);
  await parts.nth(0).click({ button: "right" });
  const menu = objectMenu(page);
  const labels = await menu.locator(":scope > [role=menuitem]").allTextContents();
  expect(labels.indexOf("Center") + 1).toBe(labels.indexOf("Drop"));
  await menu.getByRole("menuitem", { name: "Center", exact: true }).click();
  await expect
    .poll(async () => (await uiProbe(page)).objects[0]!.volumes[0]!.matrix)
    .not.toEqual(before.objects[0]!.volumes[0]!.matrix);
  const after = await uiProbe(page);
  expect(after.objects[0]!.volumes[1]!.matrix).toEqual(before.objects[0]!.volumes[1]!.matrix);
  expect(after.objects[0]!.instances[0]!.matrix).toEqual(before.objects[0]!.instances[0]!.matrix);
  await page.keyboard.press("ControlOrMeta+z");
  await expect
    .poll(async () => (await uiProbe(page)).objects[0]!.volumes[0]!.matrix)
    .toEqual(before.objects[0]!.volumes[0]!.matrix);
});

test("a part's Transform mirror changes only that part, keeps Scale to build volume grey and undoes once", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "b-input.3mf", new Uint8Array(readFileSync(`${root}${PARTS}`)));
  const parts = await openParts(page);
  const before = await uiProbe(page);
  await parts.nth(0).click({ button: "right" });
  await objectMenu(page).getByRole("menuitem", { name: "Transform", exact: true }).click();
  const sub = transform(page);
  await expect(sub.getByRole("menuitem", { name: "Scale to build volume", exact: true })).toBeDisabled();
  await sub.getByRole("menuitem", { name: "Along X Axis", exact: true }).click();
  await expect
    .poll(async () => (await uiProbe(page)).objects[0]!.volumes[0]!.matrix)
    .not.toEqual(before.objects[0]!.volumes[0]!.matrix);
  const after = await uiProbe(page);
  expect(after.objects[0]!.volumes[1]!.matrix).toEqual(before.objects[0]!.volumes[1]!.matrix);
  expect(after.objects[0]!.instances[0]!.matrix).toEqual(before.objects[0]!.instances[0]!.matrix);
  await page.keyboard.press("ControlOrMeta+z");
  await expect
    .poll(async () => (await uiProbe(page)).objects[0]!.volumes[0]!.matrix)
    .toEqual(before.objects[0]!.volumes[0]!.matrix);
});

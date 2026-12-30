// Split-to-objects Auto Drop prompt (`Plater.cpp:11018-11029`) and non-model split-to-parts.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import { lastBodyFloating } from "./platerSplitOracle";

const fixture = (name: string) =>
  new Uint8Array(readFileSync(fileURLToPath(new URL(`../../tests/parity/planar-cut/${name}`, import.meta.url))));
const rows = (page: Page) => page.getByTestId("object-list").getByRole("treeitem");
const mainToolbar = (page: Page) => page.getByRole("toolbar", { name: "Main toolbar" });
const splitObjects = (page: Page) => mainToolbar(page).getByRole("button", { name: "Split to objects", exact: true });
const dialogName = "Object with floating parts was detected";
const zOffsets = async (page: Page) =>
  (await uiProbe(page)).objects.flatMap((object) =>
    object.instances.map((instance) => Math.round(instance.matrix[14] * 1e4) / 1e4),
  );

async function loadAndSelect(page: Page, name: string, bytes = fixture(name)) {
  await openApp(page);
  await importAppFixture(page, name, bytes);
  const row = rows(page).nth(1);
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
}

test("Split to objects prompt Yes keeps Z and No or close grounds", async ({ page }) => {
  test.setTimeout(180_000);
  await loadAndSelect(page, "last-body-floating.3mf", lastBodyFloating());
  await expect.poll(() => zOffsets(page)).toEqual([6.03]);

  await splitObjects(page).click();
  const dialog = page.getByRole("dialog", { name: dialogName });
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText("Disable Auto-Drop to preserve Z positioning?");
  await expect(dialog.getByRole("button", { name: "Yes", exact: true })).toBeVisible();
  await expect(dialog.getByRole("button", { name: "No", exact: true })).toBeVisible();

  await dialog.getByRole("button", { name: "Yes", exact: true }).click();
  await expect.poll(async () => (await uiProbe(page)).objects.length).toBe(3);
  expect((await uiProbe(page)).objects.every((object) => object.instances.every((item) => !item.auto_drop))).toBe(true);
  expect(await zOffsets(page)).toEqual([6, 6, 6.06]);

  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(async () => (await uiProbe(page)).objects.length).toBe(1);
  await splitObjects(page).click();
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "No", exact: true }).click();
  await expect.poll(async () => (await uiProbe(page)).objects.length).toBe(3);
  expect((await uiProbe(page)).objects.every((object) => object.instances.every((item) => item.auto_drop))).toBe(true);
  expect(await zOffsets(page)).toEqual([6, 6, 6]);

  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(async () => (await uiProbe(page)).objects.length).toBe(1);
  await splitObjects(page).click();
  await expect(dialog).toBeVisible();
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await uiProbe(page)).objects.length).toBe(3);
  expect(await zOffsets(page)).toEqual([6, 6, 6]);
});

test("Split to objects skips the prompt with source Auto Drop off and checks instance 0 only", async ({ page }) => {
  test.setTimeout(180_000);
  await loadAndSelect(page, "split-floating-off.3mf");
  await splitObjects(page).click();
  await expect(page.getByRole("dialog", { name: dialogName })).toHaveCount(0);
  await expect.poll(async () => (await uiProbe(page)).objects.length).toBe(3);
  expect((await uiProbe(page)).objects.every((object) => object.instances.every((item) => item.auto_drop))).toBe(true);
  expect(await zOffsets(page)).toEqual([6, 6, 6]);

  await openApp(page);
  await importAppFixture(page, "split-floating-second.3mf", fixture("split-floating-second.3mf"));
  await rows(page).nth(1).click();
  await splitObjects(page).click();
  await expect(page.getByRole("dialog", { name: dialogName })).toHaveCount(0);
  await expect.poll(async () => (await uiProbe(page)).objects.length).toBe(3);
  const offsets = await zOffsets(page);
  expect(offsets.filter((_, index) => index % 2 === 0)).toEqual([6, 6, 6]);
  expect(offsets.filter((_, index) => index % 2 === 1)).toEqual([6.06, 6.06, 6.06]);
});

test("Split to parts works on a modifier volume from the part menu", async ({ page }) => {
  test.setTimeout(180_000);
  await loadAndSelect(page, "split-nonmodel-modifier.3mf");
  await rows(page).nth(1).getByRole("button", { name: "Toggle parts" }).click();
  const parts = page.getByTestId("object-list").locator(".object-row.object-part");
  await expect(parts).toHaveCount(2);
  await parts.nth(1).click();
  await expect(parts.nth(1)).toHaveAttribute("aria-selected", "true");
  const split = mainToolbar(page).getByRole("button", { name: "Split to parts", exact: true });
  await expect(split).toBeEnabled();
  await split.click();
  await expect.poll(async () => (await uiProbe(page)).objects[0].volumes.length).toBe(4);
  const volumes = (await uiProbe(page)).objects[0].volumes;
  expect(volumes.map(({ name }) => name)).toEqual([
    "cut-prism.stl",
    "cut-prism.stl_1",
    "cut-prism.stl_2",
    "cut-prism.stl_3",
  ]);
  expect(volumes.slice(1).map(({ type }) => type)).toEqual([
    "ParameterModifier",
    "ParameterModifier",
    "ParameterModifier",
  ]);
});

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";

const root = fileURLToPath(new URL("../../", import.meta.url));
const SMALL = "tests/parity/arachne-fuzzy-f1/small-padding.3mf";
const list = (page: Page) => page.getByTestId("object-list");
const objectMenu = (page: Page) => page.getByRole("menu", { name: "Object menu", exact: true });
const transform = (page: Page) => page.getByRole("menu", { name: "Transform", exact: true });

async function openObjectTransform(page: Page) {
  await list(page).locator(".object-row[data-object-id]").first().click({ button: "right" });
  await objectMenu(page).getByRole("menuitem", { name: "Transform", exact: true }).click();
  return transform(page);
}

test("Transform Convert units scales the object, grounds it and toggles Restore", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "small-padding.3mf", new Uint8Array(readFileSync(`${root}${SMALL}`)));
  let menu = await openObjectTransform(page);
  await expect(menu.getByRole("menuitem", { name: "Convert from Inches", exact: true })).toBeEnabled();
  await expect(menu.getByRole("menuitem", { name: "Convert from Meters", exact: true })).toBeEnabled();
  await expect(menu.getByRole("menuitem", { name: "Restore to Inch", exact: true })).toHaveCount(0);
  await menu.getByRole("menuitem", { name: "Convert from Inches", exact: true }).click();
  await expect.poll(async () => (await uiProbe(page)).objects[0]!.instances[0]!.matrix[14]).toBeCloseTo(10.16, 4);
  await expect.poll(async () => (await uiProbe(page)).objects[0]!.volumes[0]!.sourceInInches).toBe(true);
  menu = await openObjectTransform(page);
  await expect(menu.getByRole("menuitem", { name: "Convert from Inches", exact: true })).toHaveCount(0);
  await expect(menu.getByRole("menuitem", { name: "Restore to Inch", exact: true })).toBeEnabled();
  await menu.getByRole("menuitem", { name: "Restore to Inch", exact: true }).click();
  await expect.poll(async () => (await uiProbe(page)).objects[0]!.instances[0]!.matrix[14]).toBeCloseTo(0.4, 4);
  await expect.poll(async () => (await uiProbe(page)).objects[0]!.volumes[0]!.sourceInInches).toBeFalsy();
});

test("part and several-part Transform submenus offer Convert units", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(
    page,
    "painted-split-beam-on.3mf",
    new Uint8Array(readFileSync(`${root}tests/parity/painted-beam/painted-split-beam-on.3mf`)),
  );
  const row = list(page).locator(".object-row[data-object-id]").first();
  if ((await list(page).locator(".object-row.object-part").count()) === 0)
    await row.getByRole("button", { name: "Toggle parts" }).click();
  const parts = list(page)
    .locator(".object-row.object-part")
    .filter({ hasText: /base-box\.stl|overlay-box\.stl/ });
  await expect(parts).toHaveCount(2);
  await parts.nth(0).click({ button: "right" });
  await objectMenu(page).getByRole("menuitem", { name: "Transform", exact: true }).click();
  await expect(transform(page).getByRole("menuitem")).toHaveText(["Convert from Inches", "Convert from Meters"]);
  await page.keyboard.press("Escape");
  await parts.nth(0).click();
  await parts.nth(1).click({ modifiers: ["Control"] });
  await parts.nth(1).click({ button: "right" });
  await objectMenu(page).getByRole("menuitem", { name: "Transform", exact: true }).click();
  await expect(transform(page).getByRole("menuitem")).toHaveText(["Convert from Inches", "Convert from Meters"]);
});

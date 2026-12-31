import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";
import { poll } from "./measureFixture";
import { prismProject } from "./prismProject";
import { shownTab } from "./shownTab";
import { dragOutAndRelease } from "./pointerCaptureProbe";

const viewport = (page: Page) => shownTab(page).getByTestId("viewport");
const canvas = (page: Page) => viewport(page).locator("canvas");

async function openPrism(page: Page) {
  await openApp(page);
  await importAppFixture(page, "prism.3mf", prismProject("1 0 0 0 1 0 0 0 1 110 110 0"));
  await poll(async () => (await uiProbe(page)).objects.length).toBe(1);
  await expect(canvas(page)).toBeVisible();
}

test("camera navigation and picking capture the pointer until release outside the 3D view", async ({ page }) => {
  test.setTimeout(120_000);
  await openPrism(page);
  await dragOutAndRelease(page, canvas(page), { x: 40, y: 40 }, 2);
});

test("a selection rectangle captures the pointer until release outside the 3D view", async ({ page }) => {
  test.setTimeout(120_000);
  await openPrism(page);
  await page.getByTestId("object-list").locator(".object-row:not(.plate-row)").first().click();
  await page.keyboard.down("Shift");
  try {
    await dragOutAndRelease(page, canvas(page), { x: 40, y: 40 });
  } finally {
    await page.keyboard.up("Shift");
  }
  await expect(viewport(page).locator(".selection-rectangle")).toBeHidden();
});

test("Lay on Face captures the pointer until release outside the 3D view", async ({ page }) => {
  test.setTimeout(120_000);
  await openPrism(page);
  await page.getByTestId("object-list").locator(".object-row:not(.plate-row)").first().click();
  await page.keyboard.press("f");
  await expect(
    page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: /^Lay on Face$/ }),
  ).toHaveAttribute("aria-pressed", "true");
  await dragOutAndRelease(page, canvas(page), { x: 40, y: 40 }, 2);
});

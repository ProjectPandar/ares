import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp } from "./platerOpsOracle";
import { readFileSync } from "node:fs";
import { shownTab } from "./shownTab";

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/context-menu-viewport/", import.meta.url));
mkdirSync(artifacts, { recursive: true });

async function openEmptyPlate(page: Page) {
  await openApp(page);
  await importAppFixture(
    page,
    "small-padding.3mf",
    new Uint8Array(readFileSync(`${root}tests/parity/arachne-fuzzy-f1/small-padding.3mf`)),
  );
  const rows = page.getByTestId("object-list").locator(".object-row[data-object-id]");
  await rows.first().click({ button: "right" });
  await page
    .getByRole("menu", { name: "Object menu", exact: true })
    .getByRole("menuitem", { name: "Delete", exact: true })
    .click();
  await expect(rows).toHaveCount(0);
}

async function canvasBox(page: Page) {
  const viewport = shownTab(page).getByTestId("viewport");
  await expect(viewport).not.toHaveAttribute("data-drawing");
  return (await viewport.locator("canvas").boundingBox())!;
}

async function assertInsideWindow(page: Page, menu: ReturnType<Page["getByRole"]>) {
  const inner = await page.evaluate(() => ({ width: innerWidth, height: innerHeight }));
  const boxes = await menu.getByRole("menuitem").evaluateAll((items) =>
    items.map((item) => {
      const rect = item.getBoundingClientRect();
      return { left: rect.left, right: rect.right, top: rect.top, bottom: rect.bottom };
    }),
  );
  for (const box of boxes) {
    expect(box.left).toBeGreaterThanOrEqual(0);
    expect(box.top).toBeGreaterThanOrEqual(0);
    expect(box.right).toBeLessThanOrEqual(inner.width);
    expect(box.bottom).toBeLessThanOrEqual(inner.height);
  }
}

test("a context menu opened at the lower right stays in the window and its last row is clickable", async ({ page }) => {
  test.setTimeout(120_000);
  await openEmptyPlate(page);
  const box = await canvasBox(page);
  await page.mouse.click(box.x + box.width - 10, box.y + box.height - 10, { button: "right" });
  const menu = page.getByRole("menu", { name: "Default menu", exact: true });
  await expect(menu).toBeVisible();
  await assertInsideWindow(page, menu);
  await page.screenshot({ path: `${artifacts}default-menu-lower-right.png` });
  const [chooser] = await Promise.all([
    page.waitForEvent("filechooser"),
    menu.getByRole("menuitem", { name: "Add Models", exact: true }).click(),
  ]);
  expect(chooser.isMultiple()).toBe(true);
});

test("a submenu opened at the right edge stays in the window", async ({ page }) => {
  test.setTimeout(120_000);
  await openEmptyPlate(page);
  const box = await canvasBox(page);
  await page.mouse.click(box.x + box.width - 10, box.y + box.height - 10, { button: "right" });
  const menu = page.getByRole("menu", { name: "Default menu", exact: true });
  await expect(menu).toBeVisible();
  await menu.getByRole("menuitem", { name: "Add Primitive", exact: true }).click();
  const submenu = page.getByRole("menu", { name: "Add Primitive", exact: true });
  await expect(submenu).toBeVisible();
  await assertInsideWindow(page, submenu);
  await page.screenshot({ path: `${artifacts}submenu-right-edge.png` });
});

test("disabled rows use the inactive text colour in the plate menu and the File menu", async ({ page }) => {
  test.setTimeout(120_000);
  await openEmptyPlate(page);
  await page
    .getByTestId("object-list")
    .getByRole("treeitem", { name: /^Plate 1\b/ })
    .click({ button: "right" });
  const plate = page.getByRole("menu", { name: "Plate menu", exact: true });
  await expect(plate).toBeVisible();
  const colour = (menu: ReturnType<Page["getByRole"]>, label: string) =>
    menu
      .getByRole("menuitem", { name: label, exact: true })
      .locator(".menu-label")
      .evaluate((element) => getComputedStyle(element).color);
  expect(await colour(plate, "Delete All")).not.toBe(await colour(plate, "Lock"));
  await page.screenshot({ path: `${artifacts}plate-menu-disabled-colour.png` });
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "File", exact: true }).click();
  const file = page.getByRole("menu", { name: "File", exact: true });
  await expect(file).toBeVisible();
  expect(await colour(file, "Sync Presets")).not.toBe(await colour(file, "New Window"));
});

import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const root = fileURLToPath(new URL("../../", import.meta.url));
const MULTI = `${root}tests/parity/plater-selection/multi-selection.3mf`;
const TWO_PLATES = `${root}tests/parity/object-list-range/list.3mf`;
const field = (page: Page) => page.getByRole("searchbox", { name: "Search plate, object and part." });
const popup = (page: Page) => page.getByTestId("object-search-popup");
const hit = (page: Page) => page.getByTestId("object-search-hit");

async function open(page: Page, file: string) {
  page.setDefaultTimeout(20_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(file);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

test("typing i lists original paths in order with marked text; empty lists all; Esc clears", async ({ page }) => {
  await open(page, MULTI);
  await field(page).click();
  await expect(popup(page)).toBeVisible();
  const all = await hit(page).allTextContents();
  expect(all.length).toBeGreaterThan(10);
  await field(page).fill("i");
  await expect(hit(page)).toHaveCount(17);
  const paths = await hit(page).evaluateAll((items) => items.map((item) => item.getAttribute("title")));
  expect(paths.slice(0, 4)).toEqual([
    "Plate 1:Mirror",
    "Plate 1:Triple",
    "Plate 1:Triple:Instances",
    "Plate 1:Triple:Instances:Instance 1",
  ]);
  await expect(hit(page).first().locator("mark")).toHaveText("i");
  await field(page).fill("");
  await expect(hit(page)).toHaveCount(all.length);
  await field(page).fill("zzzz");
  await expect(hit(page)).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(popup(page)).toHaveCount(0);
  await expect(field(page)).toHaveValue("");
});

test("a hit selects the part of its copy; Escape and outside close; Ctrl+F Prepare and Preview", async ({ page }) => {
  await open(page, MULTI);
  await page.keyboard.press("Control+f");
  await expect(field(page)).toBeFocused();
  await field(page).fill("Triple:Instances:Instance 2");
  await hit(page).click();
  await expect(page.getByTestId("object-list").locator('[data-list-row="instance:300:1"]')).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expect(page.getByTestId("object-list")).toBeFocused();
  await field(page).click();
  await field(page).fill("Pair:Instances:Instance 1");
  await hit(page).click();
  await expect(page.getByTestId("object-list").locator('[data-list-row="instance:400:0"]')).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await field(page).click();
  await field(page).fill("Triple");
  await shownTab(page)
    .locator(".viewport")
    .click({ position: { x: 10, y: 10 } });
  await expect(popup(page)).toHaveCount(0);
  await page.getByRole("link", { name: "Preview" }).click();
  await page.keyboard.press("Control+f");
  await expect(popup(page)).toHaveCount(0);
});

test("a hit on plate 2 switches the plate and scrolls the row into view", async ({ page }) => {
  await open(page, TWO_PLATES);
  await page.keyboard.press("Control+f");
  await field(page).fill("Plate 2:D");
  await hit(page).click();
  await expect(page.getByRole("treeitem", { name: /^Plate 2\b/ })).toHaveAttribute("aria-selected", "true");
  await expect(page.getByTestId("object-list").locator('[data-object-id="7"]')).toHaveAttribute(
    "aria-selected",
    "true",
  );
});

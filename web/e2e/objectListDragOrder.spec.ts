import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { downloadProjectFile } from "./projectDownload";
import { readFileSync } from "node:fs";
import { strFromU8, unzipSync } from "fflate";

const FIXTURE = new URL("../../tests/parity/object-list-order/a-input.3mf", import.meta.url).pathname;

async function open(page: Page, fixture = FIXTURE) {
  page.setDefaultTimeout(20_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function objectNames(page: Page) {
  return page.getByTestId("object-list").locator(".object-row:not(.plate-row) .object-name").allTextContents();
}

async function slicedTwoPlates(page: Page, fixture: string) {
  test.setTimeout(300_000);
  await open(page, fixture);
  await page.getByRole("button", { name: "Slicing options" }).click();
  await page.getByRole("menuitemradio", { name: "Slice all" }).click();
  await page.getByRole("button", { name: "Slice all", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  await page.getByRole("link", { name: "Prepare" }).click();
}

test("dragging the third object to the front changes list and saved order, undo restores it", async ({ page }) => {
  test.setTimeout(120_000);
  await open(page);
  const list = page.getByTestId("object-list");
  const third = list.locator('[data-list-row^="object:"]').nth(2);
  const first = list.locator('[data-list-row^="object:"]').first();
  await third.dragTo(first, { targetPosition: { x: 20, y: 8 } });
  await expect.poll(() => objectNames(page)).toEqual(["C", "A", "B"]);
  const path = test.info().outputPath("after-drag.3mf");
  await downloadProjectFile(page, path);
  const entries = unzipSync(readFileSync(path));
  const model = strFromU8(entries["3D/3dmodel.model"]);
  const settings = strFromU8(entries["Metadata/model_settings.config"]);
  const names = new Map(
    [...settings.matchAll(/<object id="(\d+)"[^>]*>\s*<metadata key="name" value="([^"]*)"/g)].map((m) => [m[1], m[2]]),
  );
  const namesInOrder = [...model.matchAll(/<item objectid="(\d+)"/g)].map((m) => names.get(m[1]));
  expect(namesInOrder).toEqual(["C", "A", "B"]);
  await page.keyboard.press("Control+z");
  await expect.poll(() => objectNames(page)).toEqual(["A", "B", "C"]);
});

test("a part dropped over a modifier changes the saved part order", async ({ page }) => {
  test.setTimeout(120_000);
  await open(page, new URL("../../tests/parity/object-list-order/b-input.3mf", import.meta.url).pathname);
  const list = page.getByTestId("object-list");
  await list.getByRole("button", { name: "Toggle parts" }).first().click();
  const parts = list.locator('[data-list-row^="part:"]');
  await parts.nth(2).dragTo(parts.nth(1), { targetPosition: { x: 20, y: 8 } });
  await expect
    .poll(() => parts.locator(".object-name").allTextContents())
    .toEqual(["Base", "Modifier 2", "Modifier 1"]);
  const path = test.info().outputPath("parts.3mf");
  await downloadProjectFile(page, path);
  const settings = strFromU8(unzipSync(readFileSync(path))["Metadata/model_settings.config"]);
  expect(
    [...settings.matchAll(/<part id="\d+" subtype="[^"]*">\s*<metadata key="name" value="([^"]*)"/g)].map((m) => m[1]),
  ).toEqual(["Base", "Modifier 2", "Modifier 1"]);
});

test("a refused drop changes nothing and adds no undo step", async ({ page }) => {
  test.setTimeout(120_000);
  await open(page, new URL("../../tests/parity/object-list-order/d-input.3mf", import.meta.url).pathname);
  const list = page.getByTestId("object-list");
  await list.getByRole("button", { name: "Toggle parts" }).first().click();
  const rows = list.locator('[data-list-row^="object:"]');
  const before = await objectNames(page);
  await rows.nth(1).dragTo(rows.nth(0), { targetPosition: { x: 20, y: 8 } });
  await expect.poll(() => objectNames(page)).toEqual(before);
  const parts = list.locator('[data-list-row^="part:"]');
  await parts.nth(1).dragTo(parts.nth(0), { targetPosition: { x: 20, y: 8 } });
  await expect.poll(() => parts.locator(".object-name").allTextContents()).toEqual(["Part 1", "Modifier"]);
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await expect(page.getByRole("menuitem", { name: "Undo", exact: true })).toBeDisabled();
});

test("moving an object in the list invalidates only the result of its plate", async ({ page }) => {
  await slicedTwoPlates(page, new URL("../../tests/parity/object-list-range/list.3mf", import.meta.url).pathname);
  const rows = page.getByTestId("object-list").locator('[data-list-row^="object:"]');
  const before = await objectNames(page);
  expect(before).toEqual(["A", "B", "C", "D"]);
  await rows.nth(1).dragTo(rows.nth(0), { targetPosition: { x: 20, y: 8 } });
  await expect.poll(() => objectNames(page)).toEqual(["B", "A", "C", "D"]);
  await page.screenshot({ path: test.info().outputPath("after-drop.png") });
  await page.getByRole("link", { name: "Preview" }).click();
  const plates = page.getByRole("navigation", { name: "Plates" });
  await plates.getByRole("button", { name: "Plate 1", exact: true }).click();
  await expect(page.getByTestId("slice-summary")).toContainText("Plate not sliced");
  await plates.getByRole("button", { name: "Plate 2", exact: true }).click();
  await expect(page.getByTestId("slice-summary")).toContainText("Total");
});

test("moving a part invalidates only the result of its plate", async ({ page }) => {
  await slicedTwoPlates(page, new URL("../../tests/parity/object-list-range/list-parts.3mf", import.meta.url).pathname);
  const list = page.getByTestId("object-list");
  await list.getByRole("button", { name: "Toggle parts" }).first().click();
  const parts = list.locator('[data-list-row^="part:"]');
  await parts.nth(1).dragTo(parts.nth(0), { targetPosition: { x: 20, y: 8 } });
  await expect.poll(() => parts.locator(".object-name").allTextContents()).toEqual(["A2", "A1"]);
  await page.getByRole("link", { name: "Preview" }).click();
  const plates = page.getByRole("navigation", { name: "Plates" });
  await plates.getByRole("button", { name: "Plate 1", exact: true }).click();
  await expect(page.getByTestId("slice-summary")).toContainText("Plate not sliced");
  await plates.getByRole("button", { name: "Plate 2", exact: true }).click();
  await expect(page.getByTestId("slice-summary")).toContainText("Total");
});

test("ordering one plate keeps the other plate's result", async ({ page }) => {
  await slicedTwoPlates(page, new URL("../../tests/parity/object-list-range/list.3mf", import.meta.url).pathname);
  const list = page.getByTestId("object-list");
  await list.locator(".plate-row").filter({ hasText: "Plate 1" }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Order By" }).click();
  await page.getByRole("menu", { name: "Order By" }).getByRole("menuitem", { name: "Name", exact: true }).click();
  // GUI_ObjectList.cpp:7120-7160: sorted order differs, reload_all_objects(false, curr_plate) clears plate 1 only.
  await expect.poll(() => objectNames(page)).toEqual(["C", "B", "A", "D"]);
  await page.getByRole("link", { name: "Preview" }).click();
  const plates = page.getByRole("navigation", { name: "Plates" });
  await plates.getByRole("button", { name: "Plate 1", exact: true }).click();
  await expect(page.getByTestId("slice-summary")).toContainText("Plate not sliced");
  await plates.getByRole("button", { name: "Plate 2", exact: true }).click();
  await expect(page.getByTestId("slice-summary")).toContainText("Total");
});

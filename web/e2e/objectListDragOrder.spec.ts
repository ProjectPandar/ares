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

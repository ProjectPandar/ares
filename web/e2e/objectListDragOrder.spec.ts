import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { downloadProjectFile } from "./projectDownload";
import { readFileSync } from "node:fs";
import { strFromU8, unzipSync } from "fflate";

const FIXTURE = new URL("../../tests/parity/object-list-order/a-input.3mf", import.meta.url).pathname;

async function open(page: Page) {
  page.setDefaultTimeout(20_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(FIXTURE);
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
  const inputPath = test.info().outputPath("input.3mf");
  await downloadProjectFile(page, inputPath);
  const inputIds = [
    ...strFromU8(unzipSync(readFileSync(inputPath))["3D/3dmodel.model"]).matchAll(/<item objectid="(\d+)"/g),
  ].map((m) => m[1]);
  await expect.poll(() => objectNames(page)).toEqual(["C", "A", "B"]);
  const path = test.info().outputPath("after-drag.3mf");
  await downloadProjectFile(page, path);
  const model = strFromU8(unzipSync(readFileSync(path))["3D/3dmodel.model"]);
  const ids = [...model.matchAll(/<item objectid="(\d+)"/g)].map((m) => m[1]);
  expect(ids).toEqual([inputIds[2], inputIds[0], inputIds[1]]);
  await page.keyboard.press("Control+z");
  await expect.poll(() => objectNames(page)).toEqual(["A", "B", "C"]);
});

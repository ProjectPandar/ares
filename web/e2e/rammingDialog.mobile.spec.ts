import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { expectFits, gesture, undersized } from "./touch";

const DIR = fileURLToPath(new URL("../../target/web-e2e/ramming-phone/", import.meta.url));
const PROJECT = fileURLToPath(new URL("../../tests/parity/plater-selection/multi-selection.3mf", import.meta.url));

async function openRamming(page: Page) {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(PROJECT);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("button", { name: "Settings panel", exact: true }).click();
  const mode = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  await mode.press("End");
  await expect(mode).toHaveAttribute("aria-valuetext", "Expert settings");
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  const filament = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await filament.getByRole("tab", { name: "Multimaterial", exact: true }).click();
  await filament.getByRole("button", { name: "Set …", exact: true }).click();
  await page
    .getByRole("alertdialog", { name: "Warning", exact: true })
    .getByRole("button", { name: "OK", exact: true })
    .click();
  const dialog = page.getByRole("dialog", { name: "Ramming customization", exact: true });
  await expect(dialog).toBeVisible();
  return dialog;
}

test("the ramming window fits a phone and a finger drags a point", async ({ page }) => {
  test.setTimeout(180_000);
  mkdirSync(DIR, { recursive: true });
  page.setDefaultTimeout(20_000);
  const dialog = await openRamming(page);
  await expectFits(page, [dialog]);
  expect(await undersized(page)).toEqual([]);
  const chart = dialog.getByRole("img", { name: "Ramming line" });
  const chartBox = (await chart.boundingBox())!;
  expect(chartBox.width).toBeGreaterThanOrEqual(240);
  const volume = dialog.getByLabel("Volume", { exact: true });
  const before = await volume.inputValue();
  const point = (await dialog.getByTestId("ramming-point").nth(1).boundingBox())!;
  const x = point.x + point.width / 2;
  const y = point.y + point.height / 2;
  await gesture(page, [[{ x, y }], [{ x, y: y - 18 }], [{ x, y: y - 36 }]]);
  await expect.poll(() => volume.inputValue()).not.toBe(before);
  await page.screenshot({ path: `${DIR}phone-${test.info().project.name}.png` });
  const cancel = dialog.getByRole("button", { name: "Cancel", exact: true });
  const ok = dialog.getByRole("button", { name: "OK", exact: true });
  for (const button of [cancel, ok]) {
    await button.scrollIntoViewIfNeeded();
    await expect(button).toBeInViewport();
  }
});

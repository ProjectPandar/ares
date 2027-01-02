import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { misfits } from "./touch";
import { shownTab } from "./shownTab";

const MULTI = fileURLToPath(new URL("../../tests/parity/plater-selection/multi-selection.3mf", import.meta.url));
const field = (page: Page) => page.getByRole("searchbox", { name: "Search plate, object and part." });

test("object search fits the phone: 44 px rows, popup inside window, tap outside closes", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(MULTI);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const panel = page.getByTestId("sidebar");
  if ((await panel.getAttribute("data-open")) !== "true")
    await page.getByRole("button", { name: "Settings panel" }).click();
  await field(page).click();
  await field(page).fill("i");
  const popup = page.getByTestId("object-search-popup");
  await expect(popup).toBeVisible();
  expect(await misfits(popup.locator("[data-testid=object-search-hit]").first())).toEqual([]);
  const box = (await popup.boundingBox())!;
  const win = page.viewportSize()!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(win.width);
  expect(box.y + box.height).toBeLessThanOrEqual(win.height);
  expect(await misfits(field(page))).toEqual([]);
  await shownTab(page)
    .locator(".viewport")
    .tap({ position: { x: 20, y: 20 } });
  await expect(popup).toHaveCount(0);
});

import { expect, type Page } from "@playwright/test";
import { fileURLToPath } from "node:url";
import { test } from "./failureDiagnostics";

const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));

async function ready(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
}

test("Ctrl+R from a focused text field commits its value and slices without reloading", async ({ page }) => {
  test.setTimeout(180_000);
  await ready(page);
  await page.getByTestId("import-input").setInputFiles(fixture("planar-cut/clone-single.3mf"));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const layerHeight = page.getByRole("textbox", { name: "layer_height", exact: true });
  await layerHeight.fill("0.3");
  await expect(layerHeight).toBeFocused();
  // The key is pressed while the field still has the uncommitted value: the dispatcher must blur it
  // first, then run the Global Slice action instead of leaving Ctrl+R to the browser's reload.
  await page.keyboard.press("Control+r");
  await expect(page).toHaveURL(/#\/preview$/);
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  const path = await download.path();
  const gcode = await (await import("node:fs/promises")).readFile(path!, "utf8");
  expect(gcode).toMatch(/^; layer_height = 0\.3$/m);
});

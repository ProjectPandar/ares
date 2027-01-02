import { expect } from "@playwright/test";
import { fileURLToPath } from "node:url";
import { test } from "./failureDiagnostics";

const CUBE = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));

test("the object info box belongs to Prepare only", async ({ page }) => {
  page.setDefaultTimeout(20_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(CUBE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "cube10" }).first().click();
  const box = page.getByTestId("object-info-notice");
  await expect(box).toBeVisible();
  await page.getByRole("link", { name: "Preview" }).click();
  await expect(page.getByRole("link", { name: "Preview" })).toHaveAttribute("aria-current", "page");
  expect(await box.count()).toBe(0);
  await page.getByRole("link", { name: "Prepare" }).click();
  await expect(box).toBeVisible();
});

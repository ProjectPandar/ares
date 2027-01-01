import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";

const dome = fileURLToPath(new URL("../../tests/parity/object-layer-profiles/dome.3mf", import.meta.url));

test("the object list shows the variable layer height icon, opens the tool and fits the phone width", async ({
  page,
}) => {
  test.setTimeout(120_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(dome);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const object = page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "fixed.stl" });
  await object.getByText("fixed.stl", { exact: true }).click();
  const toggle = page.getByRole("button", { name: "Variable layer height", exact: true });
  await toggle.click();
  await page.getByRole("button", { name: "Adaptive", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  const icon = page.getByRole("button", { name: "Variable layer height for fixed.stl", exact: true });
  await expect(icon).toBeVisible();
  await toggle.click();
  await icon.click();
  await expect(page.getByRole("dialog", { name: "Variable layer height", exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Reset", exact: true }).click();
  await expect(icon).toHaveCount(0);

  await page.getByRole("button", { name: "Adaptive", exact: true }).click();
  await expect(icon).toBeVisible();
  await page.setViewportSize({ width: 390, height: 844 });
  await page.getByRole("button", { name: "Settings panel", exact: true }).click();
  const list = await page.getByTestId("object-list").boundingBox();
  const row = await object.boundingBox();
  expect(row!.x + row!.width).toBeLessThanOrEqual(list!.x + list!.width + 1);
});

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

test("the variable layer height panel and right bar follow the original window", async ({ page }) => {
  test.setTimeout(420_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(dome);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("object-list").getByText("fixed.stl", { exact: true }).click();
  await page.getByRole("button", { name: "Variable layer height", exact: true }).click();
  const panel = page.getByRole("dialog", { name: "Variable layer height", exact: true });
  await expect(panel).toBeVisible();
  await expect(panel.locator("h1")).toHaveCount(0);
  await expect(panel.getByRole("button", { name: "Close", exact: true })).toHaveCount(0);
  for (const name of ["Adaptive", "Smooth", "Reset", "Done"]) {
    await expect(panel.getByRole("button", { name, exact: true })).toBeVisible();
  }
  const help = panel.getByRole("button", { name: "Shortcuts", exact: true });
  await expect(help).toBeVisible();
  await help.hover();
  const tip = page.getByRole("tooltip");
  for (const text of [
    "Left mouse button",
    "Right mouse button",
    "Shift + Left mouse button",
    "Shift + Right mouse button",
    "Mouse wheel",
  ]) {
    await expect(tip).toContainText(text);
  }
  const brush = page.getByRole("group", { name: "Layer height brush" });
  const canvas = (await page.getByTestId("viewport").filter({ visible: true }).boundingBox())!;
  const bar = (await brush.boundingBox())!;
  expect(bar.width).toBe(70);
  expect(Math.abs(bar.x + bar.width - (canvas.x + canvas.width))).toBeLessThanOrEqual(1);
  expect(Math.abs(bar.y - canvas.y)).toBeLessThanOrEqual(1);
  expect(Math.abs(bar.height - canvas.height)).toBeLessThanOrEqual(1);
  await expect(panel.getByText("Brush width", { exact: true })).toHaveCount(0);
  await expect(panel.getByText("Layer thickness", { exact: true })).toHaveCount(0);

  await page.setViewportSize({ width: 390, height: 844 });
  const box = (await panel.boundingBox())!;
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(390);
  await expect(panel.getByRole("button", { name: "Done", exact: true })).toBeVisible();
  await panel.getByRole("button", { name: "Done", exact: true }).click();
  await expect(panel).toHaveCount(0);
});

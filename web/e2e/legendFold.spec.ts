// Preview legend folding (GCodeViewer.cpp:4394-4403, 4426, 4457-4466).
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

async function openPreview(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles("../tests/parity/custom-gcode-overview/two-plates.3mf");
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page.getByTestId("toolpaths-pending")).toHaveCount(0);
  await expect(page.getByTestId("view-type")).toBeVisible();
}

test("folding keeps only the scheme row, hides totals and the footer, and a view pick unfolds", async ({ page }) => {
  test.setTimeout(300_000);
  await openPreview(page);
  const fold = page.getByRole("button", { name: "Collapse slicing result", exact: true });
  const scheme = page.locator(".legend-scheme");
  await expect(scheme.getByRole("button", { name: "Collapse slicing result", exact: true })).toBeVisible();
  await expect(
    scheme.getByRole("button", { name: "Collapse slicing result", exact: true }).locator("img"),
  ).toBeVisible();
  await expect(scheme.getByRole("button", { name: /G-code window/ })).toBeVisible();
  await expect(scheme.getByRole("button", { name: /G-code window/ }).locator("img")).toBeVisible();
  await expect(scheme).not.toContainText("Color Scheme");
  await expect(page.getByTestId("legend-estimation")).toBeVisible();
  await expect(page.locator(".legend-roles")).toBeVisible();

  await fold.click();
  await expect(page.locator(".legend-scheme .slice-result-collapse")).toHaveAttribute("aria-expanded", "false");
  await expect(page.getByTestId("view-type")).toBeVisible();
  await expect(page.locator(".legend-scheme").getByRole("button", { name: /G-code window/ })).toBeVisible();
  await expect(page.locator(".legend-roles")).toBeHidden();
  await expect(page.getByTestId("legend-estimation")).toBeHidden();
  await expect(page.locator(".slice-result-stats")).toBeHidden();
  await expect(page.locator(".slice-result-brief")).toBeHidden();
  await expect(page.locator(".legend-custom-gcode")).toBeHidden();

  await page.getByTestId("view-type").selectOption("Speed");
  await expect(page.locator(".legend-scheme .slice-result-collapse")).toHaveAttribute("aria-expanded", "true");
  await expect(page.getByTestId("legend-estimation")).toBeVisible();
  await expect(page.getByTestId("view-type")).toHaveValue("Speed");
});

test("small screens start folded with the totals line", async ({ page }) => {
  test.setTimeout(300_000);
  await page.setViewportSize({ width: 900, height: 800 });
  await openPreview(page);
  await expect(page.locator(".legend-scheme .slice-result-collapse")).toHaveAttribute("aria-expanded", "false");
  await expect(page.getByTestId("view-type")).toBeVisible();
  await expect(page.getByTestId("legend-estimation")).toBeHidden();
  await expect(page.locator(".slice-result-brief")).toBeVisible();
  await page.getByRole("button", { name: "Expand slicing result", exact: true }).click();
  await expect(page.locator(".legend-scheme .slice-result-collapse")).toHaveAttribute("aria-expanded", "true");
  await expect(page.getByTestId("legend-estimation")).toBeVisible();
  await expect(page.locator(".slice-result-brief")).toBeHidden();
});

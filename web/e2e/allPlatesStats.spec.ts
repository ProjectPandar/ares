import { expect, test } from "@playwright/test";

const wizard = (page: import("@playwright/test").Page) => page.getByRole("dialog", { name: "Printer Selection" });

test("Statistics of All Plates appears with two non-empty plates and clears on plate or Prepare", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  const setup = wizard(page);
  await expect(setup).toBeVisible({ timeout: 60_000 });
  await setup.getByRole("checkbox", { name: "All Creality models", exact: true }).check();
  await setup.getByRole("button", { name: "Next", exact: true }).click();
  await expect(page.getByRole("dialog", { name: "Filament Selection" })).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Finish", exact: true }).click();
  await expect(setup).toHaveCount(0, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles("../tests/parity/custom-gcode-overview/two-plates.3mf");
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  const statsButton = page.getByRole("button", { name: "Statistics of All Plates", exact: true });
  await expect(statsButton).toBeVisible();
  await expect(statsButton).toContainText("Slice all");
  await statsButton.click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  await expect(page.getByTestId("toolpaths-pending")).toHaveCount(0);
  const table = page.getByRole("dialog", { name: "Statistics of All Plates" });
  await expect(table).toBeVisible({ timeout: 60_000 });
  await expect(table.locator("thead th")).toHaveText(["Filament", "Model"]);
  await expect(table.locator("tbody tr")).toHaveCount(1);
  await expect(table.locator("tbody tr td").nth(0)).toContainText("1");
  await expect(table).toContainText("Total estimation");
  await expect(table).toContainText(/Total time:/);
  await expect(table).toContainText(/Total cost:/);
  await page.getByRole("navigation", { name: "Plates" }).getByRole("button", { name: "Plate 1", exact: true }).click();
  await expect(table).toHaveCount(0);
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(table).toHaveCount(0);
  await expect(statsButton).toContainText("All Plates");
  await expect(statsButton).toContainText("Stats");
});

test("Slice all selects the all-plates statistics item and shows the table", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  const setup = wizard(page);
  await expect(setup).toBeVisible({ timeout: 60_000 });
  await setup.getByRole("checkbox", { name: "All Creality models", exact: true }).check();
  await setup.getByRole("button", { name: "Next", exact: true }).click();
  await expect(page.getByRole("dialog", { name: "Filament Selection" })).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Finish", exact: true }).click();
  await expect(setup).toHaveCount(0, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles("../tests/parity/custom-gcode-overview/two-plates.3mf");
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const nav = page.getByRole("navigation");
  await nav.getByRole("button", { name: "Slicing options", exact: true }).click();
  await page.getByRole("menuitemradio", { name: "Slice all", exact: true }).click();
  await nav.getByRole("button", { name: "Slice all", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  const table = page.getByRole("dialog", { name: "Statistics of All Plates" });
  await expect(table).toBeVisible({ timeout: 60_000 });
  await expect(page.getByRole("button", { name: "Statistics of All Plates", exact: true })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await expect(table.locator("thead th")).toHaveText(["Filament", "Model"]);
});

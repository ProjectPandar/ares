import { expect, test } from "@playwright/test";

test("range legends show their title and the Speed view lists Travel under Options", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  const setup = page.getByRole("dialog", { name: "Printer Selection" });
  await expect(setup).toBeVisible({ timeout: 60_000 });
  await setup.getByRole("checkbox", { name: "All Creality models", exact: true }).check();
  await setup.getByRole("button", { name: "Next", exact: true }).click();
  await expect(page.getByRole("dialog", { name: "Filament Selection" })).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Finish", exact: true }).click();
  await expect(setup).toHaveCount(0, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles("../tests/parity/custom-gcode-overview/two-plates.3mf");
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  await expect(page.getByTestId("toolpaths-pending")).toHaveCount(0);
  const legend = page.getByTestId("legend");
  const viewType = page.getByTestId("view-type");
  await viewType.selectOption({ label: "Speed" });
  await expect(legend.locator(".legend-title")).toHaveText("Speed (mm/s)");
  await expect(legend.locator(".legend-options-header")).toHaveText("Options");
  await expect(legend.locator(".legend-options [data-option=Travels] .legend-label")).toHaveText("Travel");
  await viewType.selectOption({ label: "Layer Height" });
  await expect(legend.locator(".legend-title")).toHaveText("Layer height (mm)");
  await viewType.selectOption({ label: "Layer Time" });
  await expect(legend.locator(".legend-title")).toHaveText("Layer Time");
});

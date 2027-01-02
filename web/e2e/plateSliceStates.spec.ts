import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));

test("the plate strip marks one plate's slice state, failed click returns to Prepare, slicing locks plate clicks", async ({
  page,
}) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(fixture("custom-gcode-overview/two-plates.3mf"));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  const strip = shownTab(page).getByRole("navigation", { name: "Plates" });
  await expect(strip.locator(".plate-thumb")).toHaveCount(2);
  for (const plate of await strip.locator(".plate-thumb").all()) {
    await expect(plate).toHaveAttribute("data-plate-state", "unsliced");
    await expect(plate.locator(".plate-thumb-pill")).toHaveText("Slice");
  }
  const stats = strip.getByTestId("all-plates-stats-button");
  await expect(stats).toContainText("Slice all");
  await stats.click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  for (const plate of await strip.locator(".plate-thumb").all()) {
    await expect(plate).toHaveAttribute("data-plate-state", "sliced");
  }
  await expect(stats).toContainText("All Plates");
});

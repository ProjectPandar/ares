import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { heldReplies, holdReplies, installReplyHold, releaseReplies } from "./replyHold";
import { shownTab } from "./shownTab";

const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));
const strip = (page: Page) => shownTab(page).getByRole("navigation", { name: "Plates" });

async function open(page: Page, path: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(fixture(path));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(strip(page).locator(".plate-thumb")).not.toHaveCount(0);
}

test("plate states go from unsliced to sliced through Slice all", async ({ page }) => {
  await open(page, "custom-gcode-overview/two-plates.3mf");
  for (const plate of await strip(page).locator(".plate-thumb").all()) {
    await expect(plate).toHaveAttribute("data-plate-state", "unsliced");
    await expect(plate.locator(".plate-thumb-pill")).toHaveText("Slice");
  }
  const stats = strip(page).getByTestId("all-plates-stats-button");
  await expect(stats).toContainText("Slice all");
  await stats.click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  for (const plate of await strip(page).locator(".plate-thumb").all()) {
    await expect(plate).toHaveAttribute("data-plate-state", "sliced");
  }
  await expect(stats).toContainText("All Plates");
});

test("plate buttons are locked while a slice runs", async ({ page }) => {
  await page.addInitScript(installReplyHold, "platerSliceWithProfiles");
  await open(page, "custom-gcode-overview/two-plates.3mf");
  await holdReplies(page);
  await strip(page).getByTestId("all-plates-stats-button").click();
  await expect.poll(() => heldReplies(page)).toBeGreaterThan(0);
  await expect(strip(page).locator(".plate-thumb").first()).toBeDisabled();
  await expect(strip(page).getByTestId("all-plates-stats-button")).toBeDisabled();
  await releaseReplies(page);
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
});

test("a failed plate shows failed and its click returns to Prepare with that plate selected", async ({ page }) => {
  await open(page, "plate-slice-states/one-fails.3mf");
  await strip(page).getByTestId("all-plates-stats-button").click();
  await expect(page.getByTestId("status")).toHaveText(
    "Slicing failed: Some objects are located over the boundary of the heated bed.",
    { timeout: 240_000 },
  );
  const failed = strip(page).locator('.plate-thumb[data-plate-state="failed"]');
  await expect(failed).toHaveCount(1);
  await failed.click();
  await expect(page).toHaveURL(/\/prepare$/);
  await expect(page.getByTestId("object-list").getByRole("treeitem", { name: /^Plate 2\b/ })).toHaveAttribute(
    "aria-selected",
    "true",
  );
});

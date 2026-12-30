import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));

test("loading a cut object with connectors shows the UpdatedItemsInfo notice", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page
    .getByTestId("import-input")
    .setInputFiles(`${repositoryRoot}tests/parity/split-painting/meta-part-parts-native.3mf`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const notice = page.getByTestId("updated-items-notice");
  await expect(notice).toContainText("1 object was loaded as a part of cut object.");
  await expect(notice).toHaveAttribute("data-level", "print-info");
  await notice.getByRole("button", { name: "Close", exact: true }).click();
  await expect(notice).toHaveCount(0);
});

test("a cut object without connectors does not show the notice", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page
    .getByTestId("import-input")
    .setInputFiles(`${repositoryRoot}tests/parity/window-export/cut-connectors.3mf`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("updated-items-notice")).toHaveCount(0);
});

import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const fixture = `${repositoryRoot}tests/parity/window-export/one-part.3mf`;

test("setting print sequence to By Object shows the PrintInfo notice until changed away", async ({ page }) => {
  test.setTimeout(180_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("project-input").setInputFiles(fixture);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("tab", { name: "Others", exact: true }).click();
  const sequence = page.getByRole("combobox", { name: "print_sequence", exact: true });
  await expect(sequence).toHaveValue("by layer");
  const notice = page.getByTestId("seq-print-info-notice");
  await expect(notice).toHaveCount(0);
  await sequence.selectOption("by object");
  await expect(notice).toContainText(
    "Print By Object:\nWe suggest using auto-arrange to avoid collisions when printing.",
  );
  await expect(notice).toHaveAttribute("data-level", "print-info");
  await notice.getByRole("button", { name: "Close", exact: true }).click();
  await expect(notice).toHaveCount(0);
  await sequence.selectOption("by layer");
  await sequence.selectOption("by object");
  await expect(notice).toContainText("Print By Object:");
  await sequence.selectOption("by layer");
  await expect(notice).toHaveCount(0);
});

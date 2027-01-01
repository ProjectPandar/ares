import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { heldReplies, holdReplies, installReplyHold, releaseReplies } from "./replyHold";

const cube = fileURLToPath(new URL("../../tests/parity/cube10.stl", import.meta.url));
const pictures = fileURLToPath(new URL("../../target/web-e2e/slicing-panel/", import.meta.url));

// SlicingProgressNotification: PROGRESS while the slice runs, COMPLETED for three seconds (get_duration).
test("the slicing panel shows the running slice, a tip on request and its end", async ({ page }) => {
  test.setTimeout(120_000);
  await page.addInitScript(installReplyHold, "platerSliceWithProfiles");
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(cube);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const panel = page.getByRole("region", { name: "Slicing progress", exact: true });
  const slice = page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true });
  await expect(panel).toHaveCount(0);

  await holdReplies(page);
  await slice.click();
  await expect.poll(() => heldReplies(page)).toBe(1);
  await expect(panel.getByText(/^Slicing plate 1: .+\.$/)).toBeVisible();
  await expect(panel.getByText(/^\d+%$/)).toBeVisible();
  await page.screenshot({ path: `${pictures}folded.png` });
  await panel.getByRole("button", { name: "Daily Tips", exact: true }).click();
  await expect(panel.getByTestId("daily-tip-page")).toHaveText(/^\d+\/37$/);
  await page.screenshot({ path: `${pictures}tip.png` });
  await releaseReplies(page);
  await expect(panel.getByText("Slice complete", { exact: true })).toBeVisible();
  await expect(panel).toHaveCount(0, { timeout: 6_000 });

  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await expect(panel).toHaveCount(0);
  const layerHeight = page.getByRole("textbox", { name: "layer_height", exact: true });
  await layerHeight.fill("0.24");
  await layerHeight.press("Enter");
  await holdReplies(page);
  await slice.click();
  await expect.poll(() => heldReplies(page)).toBe(1);
  await expect(panel.getByTestId("daily-tip-page")).toBeVisible();
  await panel.getByRole("button", { name: "Collapse", exact: true }).click();
  await expect(panel.getByTestId("daily-tip-page")).toHaveCount(0);
  await releaseReplies(page);
});

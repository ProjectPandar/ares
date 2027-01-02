import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { heldReplies, holdReplies, installReplyHold, releaseReplies } from "./replyHold";
import { openFile } from "./openFile";

const twoPlates = fileURLToPath(new URL("../../tests/parity/custom-gcode-overview/two-plates.3mf", import.meta.url));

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

  await page.getByRole("button", { name: "Help", exact: true }).click();
  await page.getByRole("menuitem", { name: "Show Tip of the Day", exact: true }).click();
  const tips = page.getByRole("dialog", { name: "Daily Tips", exact: true });
  await expect(tips).toBeVisible();
  await holdReplies(page);
  await slice.click();
  await expect.poll(() => heldReplies(page)).toBe(1);
  await expect(tips).toHaveCount(0);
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

test("choosing a plate that is already sliced shows no slicing panel", async ({ page }) => {
  test.setTimeout(180_000);
  await openFile(page, twoPlates);
  const panel = page.getByRole("region", { name: "Slicing progress", exact: true });
  const topLayer = page.getByRole("slider", { name: "Top layer", exact: true });
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  const nav = page.getByRole("navigation");
  await nav.getByRole("button", { name: "Slicing options", exact: true }).click();
  await page.getByRole("menuitemradio", { name: "Slice all", exact: true }).click();
  await nav.getByRole("button", { name: "Slice all", exact: true }).click();
  await expect(panel.getByText("Slice complete", { exact: true })).toBeVisible({ timeout: 60_000 });
  await expect(panel).toHaveCount(0, { timeout: 6_000 });
  const top = (await topLayer.getAttribute("aria-valuemax"))!;
  await topLayer.press("ArrowDown");
  await expect(topLayer).not.toHaveAttribute("aria-valuenow", top);
  await page.getByRole("navigation", { name: "Plates" }).getByRole("button", { name: "Plate 1", exact: true }).click();
  await expect(topLayer).toHaveAttribute("aria-valuenow", top);
  expect(await panel.count()).toBe(0);
});

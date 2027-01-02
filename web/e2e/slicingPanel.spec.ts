import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { heldReplies, holdReplies, installReplyHold, releaseReplies } from "./replyHold";
import { openFile } from "./openFile";

const smallPlates = fileURLToPath(new URL("./fixtures/sliceAll/small-plates.3mf", import.meta.url));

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

async function openCube(page: import("@playwright/test").Page) {
  await page.addInitScript(installReplyHold, "platerSliceWithProfiles");
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(cube);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

test("Cancel stops the running slice and shows Slicing Canceled", async ({ page }) => {
  test.setTimeout(120_000);
  await openCube(page);
  const panel = page.getByRole("region", { name: "Slicing progress", exact: true });
  const slice = page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true });
  await holdReplies(page);
  await slice.click();
  await expect.poll(() => heldReplies(page)).toBe(1);
  await expect(panel.getByRole("button", { name: "Cancel", exact: true })).toBeVisible();
  await panel.getByRole("button", { name: "Cancel", exact: true }).click();
  await releaseReplies(page);
  await expect(panel.getByText("Slicing Canceled", { exact: true })).toBeVisible();
  await expect(panel.getByRole("button", { name: "Cancel", exact: true })).toHaveCount(0);
  await expect(panel.getByRole("button", { name: "Close", exact: true })).toBeVisible();
  await expect(slice).toBeEnabled();
  await expect(page.getByRole("button", { name: "Export G-code file", exact: true })).toBeDisabled();
  await expect(panel).toHaveCount(0, { timeout: 6_000 });
});

test("Slice all stops after the canceled plate and never starts the next", async ({ page }) => {
  test.setTimeout(180_000);
  await page.addInitScript(() => {
    (window as unknown as { aresSliceRequests: number }).aresSliceRequests = 0;
    const post = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function (this: Worker, message: unknown, transfer?: Transferable[]) {
      if ((message as { kind?: string } | null)?.kind === "platerSliceWithProfiles")
        (window as unknown as { aresSliceRequests: number }).aresSliceRequests += 1;
      return post.call(this, message, transfer as StructuredSerializeOptions);
    } as typeof Worker.prototype.postMessage;
  });
  await page.addInitScript(installReplyHold, "platerSliceWithProfiles");
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(smallPlates);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const panel = page.getByRole("region", { name: "Slicing progress", exact: true });
  const nav = page.getByRole("navigation");
  await nav.getByRole("button", { name: "Slicing options", exact: true }).click();
  await page.getByRole("menuitemradio", { name: "Slice all", exact: true }).click();
  await holdReplies(page);
  await nav.getByRole("button", { name: "Slice all", exact: true }).click();
  await expect.poll(() => heldReplies(page)).toBe(1);
  await panel.getByRole("button", { name: "Cancel", exact: true }).click();
  await releaseReplies(page);
  await expect(panel.getByText("Slicing Canceled", { exact: true })).toBeVisible();
  expect(await page.evaluate(() => (window as unknown as { aresSliceRequests: number }).aresSliceRequests)).toBe(1);
  await expect(panel).toHaveCount(0, { timeout: 6_000 });
  expect(await page.evaluate(() => (window as unknown as { aresSliceRequests: number }).aresSliceRequests)).toBe(1);
});

test("after Cancel a new Slice plate finishes normally", async ({ page }) => {
  test.setTimeout(180_000);
  await openCube(page);
  const panel = page.getByRole("region", { name: "Slicing progress", exact: true });
  const slice = page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true });
  await holdReplies(page);
  await slice.click();
  await expect.poll(() => heldReplies(page)).toBe(1);
  await panel.getByRole("button", { name: "Cancel", exact: true }).click();
  await releaseReplies(page);
  await expect(panel).toHaveCount(0, { timeout: 10_000 });
  await expect(slice).toBeEnabled();
  await slice.click();
  await expect(panel.getByText("Slice complete", { exact: true })).toBeVisible({ timeout: 60_000 });
});

const iconOf = (button: import("@playwright/test").Locator) =>
  button.evaluate((element) => decodeURIComponent(getComputedStyle(element).backgroundImage));

test("the panel shows the octagon while slicing and the theme's cross at the end", async ({ page }) => {
  test.setTimeout(120_000);
  await openCube(page);
  const panel = page.getByRole("region", { name: "Slicing progress", exact: true });
  const slice = page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true });
  for (const [theme, cross, toggle] of [
    ["dark", "#54545a", "Light theme"],
    ["light", "#e9e9e9", "Dark theme"],
  ] as const) {
    const body = page.locator("html");
    for (let attempt = 0; attempt < 2 && (await body.getAttribute("data-theme")) !== theme; attempt += 1)
      await page.getByRole("button", { name: toggle, exact: true }).click();
    await expect(body).toHaveAttribute("data-theme", theme);
    await holdReplies(page);
    await slice.click();
    await expect.poll(() => heldReplies(page)).toBe(1);
    const cancel = panel.getByRole("button", { name: "Cancel", exact: true });
    expect(await iconOf(cancel)).toContain("#ff6f00");
    await page.screenshot({ path: `${pictures}cancel-${theme}.png` });
    await cancel.click();
    await releaseReplies(page);
    const close = panel.getByRole("button", { name: "Close", exact: true });
    await expect(close).toBeVisible();
    expect(await iconOf(close)).toContain(cross);
    await page.screenshot({ path: `${pictures}canceled-${theme}.png` });
    await expect(panel).toHaveCount(0, { timeout: 6_000 });
  }
});

import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";

test("Prepare edits render no plate thumbnails; Preview shows them", async ({ page }) => {
  test.setTimeout(120_000);
  await page.addInitScript(
    (config) => localStorage.setItem("ares.config", JSON.stringify({ ...config, enablePrimitiveSizeDialog: false })),
    FIRST_RUN_CONFIG,
  );
  await page.addInitScript(() => {
    const counters = { readPixels: 0, toDataURL: 0 };
    (window as unknown as { platePictureCounters: typeof counters }).platePictureCounters = counters;
    const readPixels = WebGL2RenderingContext.prototype.readPixels as (...args: unknown[]) => void;
    WebGL2RenderingContext.prototype.readPixels = function (...args: unknown[]) {
      counters.readPixels += 1;
      readPixels.apply(this, args);
    };
    const toDataURL = HTMLCanvasElement.prototype.toDataURL;
    HTMLCanvasElement.prototype.toDataURL = function (this: HTMLCanvasElement, ...args: Parameters<typeof toDataURL>) {
      counters.toDataURL += 1;
      return toDataURL.apply(this, args);
    };
  });
  await page.goto("/?probes=0");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({
    timeout: 120_000,
  });
  await page
    .getByTestId("import-input")
    .setInputFiles(fileURLToPath(new URL("fixtures/sliceAll/small-plates.3mf", import.meta.url)));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 120_000,
  });
  await page
    .getByTestId("object-list")
    .getByRole("treeitem", { name: /p5_cube1/ })
    .first()
    .click();
  const positionX = page.getByRole("textbox", {
    name: "Position X",
    exact: true,
  });
  await positionX.fill("50");
  await positionX.press("Enter");
  await expect(positionX).toHaveValue("50.00");
  const counters = () =>
    page.evaluate(
      () =>
        (
          window as unknown as {
            platePictureCounters: { readPixels: number; toDataURL: number };
          }
        ).platePictureCounters,
    );
  await expect.poll(counters).toEqual({ readPixels: 0, toDataURL: 0 });
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page.locator(".plate-thumb img")).toHaveCount(4, {
    timeout: 60_000,
  });
  expect((await counters()).readPixels).toBeGreaterThanOrEqual(4);
  expect((await counters()).toDataURL).toBeGreaterThanOrEqual(4);
});

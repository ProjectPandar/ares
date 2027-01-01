import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";

const project = fileURLToPath(new URL("fixtures/openPlatePictures/six-plates.3mf", import.meta.url));

test("opening a six-plate project builds its models once and draws each plate picture once", async ({ page }) => {
  test.setTimeout(120_000);
  await page.goto("/?probes=1");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({
    timeout: 60_000,
  });
  await page.evaluate(() => {
    const counters = { readPixels: 0, toDataURL: 0 };
    (window as unknown as { platePictureCounters: typeof counters }).platePictureCounters = counters;
    for (const proto of [WebGLRenderingContext.prototype, WebGL2RenderingContext.prototype]) {
      const original = proto.readPixels;
      proto.readPixels = function (this: WebGLRenderingContext, ...args: Parameters<typeof original>) {
        counters.readPixels += 1;
        return original.apply(this, args);
      };
    }
    const toDataURL = HTMLCanvasElement.prototype.toDataURL;
    HTMLCanvasElement.prototype.toDataURL = function (this: HTMLCanvasElement, ...args: Parameters<typeof toDataURL>) {
      counters.toDataURL += 1;
      return toDataURL.apply(this, args);
    };
  });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 90_000,
  });
  const builds = await page
    .getByTestId("viewport")
    .evaluateAll((nodes) => nodes.map((node) => (node as HTMLElement).dataset.modelBuilds ?? "0"));
  expect(builds).toEqual(["1", "1"]);
  await expect
    .poll(() =>
      page.evaluate(
        () => (window as unknown as { platePictureCounters: { readPixels: number } }).platePictureCounters.readPixels,
      ),
    )
    .toBe(6);
  const counters = await page.evaluate(
    () =>
      (
        window as unknown as {
          platePictureCounters: { readPixels: number; toDataURL: number };
        }
      ).platePictureCounters,
  );
  expect(counters).toEqual({ readPixels: 6, toDataURL: 6 });
});

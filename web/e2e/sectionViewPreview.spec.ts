import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { setView } from "./groupTransformPointer";
import { viewport } from "./groupTransformSupport";
import { importAppFixture, openApp } from "./platerOpsOracle";
import { observeDrawings, pixelAtWorld, settle, toolpathColourNear, waitForFrame } from "./previewFrame";

const fixture = (name: string) =>
  readFileSync(fileURLToPath(new URL(`../../tests/parity/plater-shading/${name}`, import.meta.url)));

async function storeCanvas(page: Page) {
  await page.evaluate(() => {
    const source = document.querySelector<HTMLCanvasElement>(".tab-pane:not([hidden]) [data-testid=viewport] canvas")!;
    const gl = source.getContext("webgl2");
    gl?.finish();
    if (gl) gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
    const copy = document.createElement("canvas");
    copy.width = source.width;
    copy.height = source.height;
    const context = copy.getContext("2d")!;
    context.drawImage(source, 0, 0);
    (window as unknown as { sectionBefore: ImageData }).sectionBefore = context.getImageData(
      0,
      0,
      source.width,
      source.height,
    );
  });
}

async function changedPixels(page: Page): Promise<number> {
  return page.evaluate(() => {
    const source = document.querySelector<HTMLCanvasElement>(".tab-pane:not([hidden]) [data-testid=viewport] canvas")!;
    const gl = source.getContext("webgl2");
    gl?.finish();
    if (gl) gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
    const copy = document.createElement("canvas");
    copy.width = source.width;
    copy.height = source.height;
    const context = copy.getContext("2d")!;
    context.drawImage(source, 0, 0);
    const now = context.getImageData(0, 0, source.width, source.height).data;
    const before = (window as unknown as { sectionBefore: ImageData }).sectionBefore.data;
    let changed = 0;
    for (let index = 0; index < now.length; index += 4) {
      if (
        Math.abs(now[index] - before[index]) > 8 ||
        Math.abs(now[index + 1] - before[index + 1]) > 8 ||
        Math.abs(now[index + 2] - before[index + 2]) > 8
      )
        changed++;
    }
    return changed;
  });
}

test("Section view in Preview cuts away the camera-side toolpaths", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await observeDrawings(page);
  await importAppFixture(page, "shapes.3mf", fixture("shapes.3mf"));
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", {
    timeout: 180_000,
  });
  await expect(page.getByTestId("toolpaths-pending")).toHaveCount(0);
  const preview = page.getByRole("link", { name: "Preview", exact: true });
  if (await preview.isVisible()) await preview.click();
  await expect(viewport(page)).toHaveAttribute("data-segment-sizes", /^\d+:/, {
    timeout: 120_000,
  });
  await settle(page);
  await waitForFrame(page, () => setView(page, "Top"));

  const top = [75, 128, 29.9] as const;
  await expect
    .poll(async () => (await toolpathColourNear(page, top))[0], {
      message: "top layer colour appears after the Top view frame",
      timeout: 30_000,
    })
    .toBeGreaterThan(150);
  const before = await toolpathColourNear(page, top);
  const beforePixel = await pixelAtWorld(page, top);
  expect(before[0], `top layer colour ${before}`).toBeGreaterThan(150);
  await storeCanvas(page);

  const toolbar = page.getByRole("toolbar", { name: "Canvas toolbar" });
  await toolbar.getByRole("button", { name: "Section view button" }).click();
  const panel = page.getByRole("region", { name: "Section view" });
  await expect(panel).toBeVisible();
  const ratio = panel.getByRole("spinbutton", { name: "Section view ratio" });
  await ratio.click();
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.type("0.50");
  await page.keyboard.press("Enter");
  await panel.getByRole("button", { name: "Set viewing angle", exact: true }).click();

  await expect
    .poll(
      async () => {
        await settle(page);
        return changedPixels(page);
      },
      {
        message: "Preview must cut and redraw when the section plane is active",
        timeout: 30_000,
      },
    )
    .toBeGreaterThan(1000);
  expect(await pixelAtWorld(page, top), "the top layer is behind the cut").not.toEqual(beforePixel);
  expect(await toolpathColourNear(page, top), "the top layer colour is cut away").not.toEqual(before);

  await panel.getByRole("button", { name: "Reset section view" }).click();
  await expect.poll(async () => toolpathColourNear(page, top), { timeout: 30_000 }).toEqual(before);
});

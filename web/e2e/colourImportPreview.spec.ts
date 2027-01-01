import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { artifacts, file, importCase, openPage } from "./colourImportHelpers";

test("the textured OBJ Original preview samples the texture", async ({ page }) => {
  test.setTimeout(120_000);
  await openPage(page);
  const dialog = await importCase(page, [file("textured_png.obj"), file("textured_png.mtl"), file("two_color.png")]);
  await expect
    .poll(
      () =>
        dialog.locator("canvas").evaluate((canvas: HTMLCanvasElement) => {
          const copy = document.createElement("canvas");
          copy.width = canvas.width;
          copy.height = canvas.height;
          const context = copy.getContext("2d")!;
          context.drawImage(canvas, 0, 0);
          const data = context.getImageData(0, 0, copy.width, copy.height).data;
          let red = 0;
          let blue = 0;
          for (let index = 0; index < data.length; index += 4) {
            if (data[index] > data[index + 2] + 20) red++;
            if (data[index + 2] > data[index] + 20) blue++;
          }
          return red > 100 && blue > 100;
        }),
      { timeout: 15_000 },
    )
    .toBe(true);
  await page.screenshot({ path: `${artifacts}textured-dialog.png` });
});

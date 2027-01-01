import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { file, importDialog, openPage } from "./colourImportHelpers";

test("the preview releases its WebGL context after twenty opens", async ({ page }) => {
  test.setTimeout(180_000);
  await openPage(page);
  for (let index = 0; index < 20; index += 1) {
    await page.getByTestId("import-input").setInputFiles([file("vertex_colors.obj")]);
    const dialog = importDialog(page);
    await expect(dialog).toBeVisible({ timeout: 30_000 });
    await dialog.getByRole("button", { name: "Close", exact: true }).click();
    await expect(dialog).toHaveCount(0);
    await expect(page.getByTestId("status")).not.toContainText("Loading", { timeout: 30_000 });
  }
  const lost = await page
    .locator("canvas")
    .first()
    .evaluate((canvas: HTMLCanvasElement) => {
      const context = canvas.getContext("webgl2") ?? canvas.getContext("webgl");
      return context ? context.isContextLost() : null;
    });
  expect(lost).toBe(false);
});

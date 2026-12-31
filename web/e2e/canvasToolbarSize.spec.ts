import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { openApp } from "./platerOpsOracle";

test("The canvas toolbar buttons are 36 px, on touch screens 44 px", async ({ page, hasTouch }) => {
  page.setDefaultTimeout(20_000);
  await openApp(page);
  const toolbar = page.getByRole("toolbar", { name: "Canvas toolbar" });
  const size = hasTouch ? 44 : 36;
  for (const name of ["Section view button", "View menu", "Fit camera to scene or selected object."]) {
    const box = (await toolbar.getByRole("button", { name, exact: true }).boundingBox())!;
    expect([box.width, box.height]).toEqual([size, size]);
  }
  for (const theme of ["light", "dark"]) {
    await page.evaluate((next) => {
      document.documentElement.dataset.theme = next;
    }, theme);
    for (const name of ["Section view button", "View menu", "Fit camera to scene or selected object."]) {
      const button = toolbar.getByRole("button", { name, exact: true });
      await button.hover();
      await expect(button.locator("img.orca-icon:visible")).toHaveCount(1);
    }
  }
});

import { expect, type Page } from "@playwright/test";

/** Opens a 3MF project through the hidden input and waits until it is ready to slice. */
export async function openFile(page: Page, path: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

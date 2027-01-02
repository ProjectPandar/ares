import { expect, type Locator, type Page } from "@playwright/test";

/** Imports preset files through File > Import > Import Configs and confirms the Import result window. */
export async function importPresets(page: Page, files: Parameters<Locator["setInputFiles"]>[0]) {
  await page.getByTestId("preset-import-input").setInputFiles(files);
  const result = page.getByRole("dialog", { name: "Import result", exact: true });
  await result.getByRole("button", { name: "OK", exact: true }).click({ timeout: 30_000 });
  await expect(result).toHaveCount(0);
}

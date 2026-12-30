import { expect, type Download, type Page } from "@playwright/test";

/** Saves the current project through File › Save Project as… (enabled even when it is clean). */
export async function downloadProjectFile(page: Page, path: string): Promise<Download> {
  await page.getByRole("button", { name: "File", exact: true }).click();
  const saveAs = page.getByRole("menuitem", { name: "Save Project as…", exact: true });
  await expect(saveAs).toBeEnabled();
  await saveAs.click();
  const dialog = page.getByRole("dialog", { name: "Save file as" });
  await expect(dialog).toBeVisible();
  const [download] = await Promise.all([
    page.waitForEvent("download", { timeout: 180_000 }),
    dialog.getByRole("button", { name: "Save", exact: true }).click(),
  ]);
  await download.saveAs(path);
  return download;
}

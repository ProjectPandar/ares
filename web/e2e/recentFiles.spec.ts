import { basename } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const PROJECT = `${repositoryRoot}tests/parity/orca_cli_ender3.3mf`;
const projectName = basename(PROJECT);

const fileButton = (page: Page) => page.getByRole("button", { name: "File", exact: true });
const recentMenu = (page: Page) => page.getByRole("menu", { name: "Recent files", exact: true });
async function openRecent(page: Page) {
  await fileButton(page).click();
  await page.getByRole("menuitem", { name: "Recent files", exact: true }).hover();
  await expect(recentMenu(page)).toBeVisible();
}
const recentItems = (page: Page) => recentMenu(page).getByRole("menuitem").allTextContents();

test("recent files store copies newest first, reopen, report a missing copy and clear", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(PROJECT);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await openRecent(page);
  expect(await recentItems(page)).toEqual([projectName, "Clear Recent Files"]);
  await page.getByTestId("status").click();

  await fileButton(page).click();
  await page.getByRole("menuitem", { name: "Save Project as…", exact: true }).click();
  const saveAs = page.getByRole("dialog", { name: "Save file as" });
  await saveAs.getByRole("textbox", { name: "Project name" }).fill("Renamed Project");
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    saveAs.getByRole("button", { name: "Save", exact: true }).click(),
  ]);
  expect(download.suggestedFilename()).toBe("Renamed Project.3mf");
  await expect(page.locator(".titlebar-title")).toHaveText("Renamed Project - Ares");
  await openRecent(page);
  expect(await recentItems(page)).toEqual(["Renamed Project.3mf", projectName, "Clear Recent Files"]);
  await recentMenu(page).getByRole("menuitem", { name: projectName, exact: true }).click();
  await page.waitForTimeout(200);
  await expect(page.getByTestId("workspace")).not.toHaveAttribute("inert");
  await expect(page.locator(".titlebar-title")).toHaveText(`${projectName} - Ares`);
  await openRecent(page);
  expect(await recentItems(page)).toEqual([projectName, "Renamed Project.3mf", "Clear Recent Files"]);
  await page.getByTestId("status").click();

  await page.evaluate(async (filename) => {
    const db = await new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open("ares-recent", 1);
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
    });
    await new Promise<void>((resolve, reject) => {
      const transaction = db.transaction("recent", "readwrite");
      const store = transaction.objectStore("recent");
      const request = store.getAll();
      request.onsuccess = () => {
        for (const record of request.result as { id: number; filename: string }[])
          if (record.filename === filename) store.delete(record.id);
      };
      transaction.oncomplete = () => resolve();
      transaction.onerror = () => reject(transaction.error);
    });
    db.close();
  }, projectName);
  await openRecent(page);
  await recentMenu(page).getByRole("menuitem", { name: projectName, exact: true }).click();
  const error = page.getByRole("alertdialog", { name: "Error" });
  await expect(error).toContainText("The project is no longer available.");
  await error.getByRole("button", { name: "OK", exact: true }).click();
  await openRecent(page);
  expect(await recentItems(page)).toEqual(["Renamed Project.3mf", "Clear Recent Files"]);
  await recentMenu(page).getByRole("menuitem", { name: "Clear Recent Files", exact: true }).click();
  await fileButton(page).click();
  await expect(page.getByRole("menuitem", { name: "Recent files", exact: true })).toHaveAttribute(
    "aria-disabled",
    "true",
  );
  await expect(page.getByRole("menuitem", { name: "Recent files", exact: true })).toHaveAccessibleDescription(
    "No recent files.",
  );
});

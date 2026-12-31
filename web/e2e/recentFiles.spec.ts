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
  await expect(recentMenu(page).getByRole("menuitem", { name: projectName, exact: true })).toBeVisible();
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
  await expect(recentMenu(page).getByRole("menuitem", { name: "Renamed Project.3mf", exact: true })).toBeVisible();
  expect(await recentItems(page)).toEqual(["Renamed Project.3mf", projectName, "Clear Recent Files"]);
  await page.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open("ares-recent", 1);
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
    });
    const values = await new Promise<[IDBValidKey, Blob | Uint8Array][]>((resolve, reject) => {
      const transaction = db.transaction("files", "readonly");
      const files = transaction.objectStore("files");
      const keys = files.getAllKeys();
      const items = files.getAll();
      transaction.oncomplete = () =>
        resolve(
          (keys.result as IDBValidKey[]).map((key, index) => [key, (items.result as (Blob | Uint8Array)[])[index]]),
        );
      transaction.onerror = () => reject(transaction.error);
    });
    const converted: [IDBValidKey, Uint8Array<ArrayBuffer>][] = [];
    for (const [key, value] of values) {
      if (value instanceof Blob) converted.push([key, new Uint8Array(await value.arrayBuffer())]);
    }
    await new Promise<void>((resolve, reject) => {
      const transaction = db.transaction("files", "readwrite");
      const files = transaction.objectStore("files");
      for (const [key, value] of converted) files.put(value, key);
      transaction.oncomplete = () => resolve();
      transaction.onerror = () => reject(transaction.error);
    });
    db.close();
  });
  await recentMenu(page).getByRole("menuitem", { name: projectName, exact: true }).click();
  await expect(page.locator(".titlebar-title")).toHaveText(`${projectName} - Ares`);
  await openRecent(page);
  await expect(recentMenu(page).getByRole("menuitem", { name: projectName, exact: true })).toBeVisible();
  expect(await recentItems(page)).toEqual([projectName, "Renamed Project.3mf", "Clear Recent Files"]);
  await page.getByTestId("status").click();

  await page.evaluate(async (filename) => {
    const db = await new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open("ares-recent", 1);
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
    });
    if (db.version !== 1) throw new Error(`recent database version ${db.version}`);
    await new Promise<void>((resolve, reject) => {
      const transaction = db.transaction(["entries", "files"], "readwrite");
      const entries = transaction.objectStore("entries");
      const files = transaction.objectStore("files");
      const request = entries.getAll();
      request.onsuccess = () => {
        for (const record of request.result as { id: number; filename: string }[])
          if (record.filename === filename) {
            entries.delete(record.id);
            files.delete(record.id);
          }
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

test("recent files keep 18 copies newest first across a page reload", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(PROJECT);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  for (let index = 1; index <= 19; index += 1) {
    await fileButton(page).click();
    await page.getByRole("menuitem", { name: "Save Project as…", exact: true }).click();
    const dialog = page.getByRole("dialog", { name: "Save file as" });
    await dialog.getByRole("textbox", { name: "Project name" }).fill(`p${index}`);
    const [download] = await Promise.all([
      page.waitForEvent("download"),
      dialog.getByRole("button", { name: "Save", exact: true }).click(),
    ]);
    expect(download.suggestedFilename()).toBe(`p${index}.3mf`);
    await expect(page.locator(".titlebar-title")).toHaveText(`p${index} - Ares`);
  }
  await openRecent(page);
  await expect(recentMenu(page).getByRole("menuitem", { name: "p19.3mf", exact: true })).toBeVisible();
  await expect.poll(async () => (await recentItems(page)).length).toBe(19);
  const expected = [...Array.from({ length: 18 }, (_, index) => `p${19 - index}.3mf`), "Clear Recent Files"];
  expect(await recentItems(page)).toEqual(expected);
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await openRecent(page);
  await expect(recentMenu(page).getByRole("menuitem", { name: "p19.3mf", exact: true })).toBeVisible();
  expect(await recentItems(page)).toEqual(expected);
});

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { backupDb, FIXTURE, open, repositoryRoot, stored, tick } from "./autoBackupPage";
import { test } from "./failureDiagnostics";

const FOLDER = "target/web-e2e/engine-crash/";
function overflowing(name: string) {
  const entries = unzipSync(readFileSync(repositoryRoot + FIXTURE));
  const key = "Metadata/project_settings.config";
  const config = JSON.parse(strFromU8(entries[key])) as Record<string, unknown>;
  config.machine_start_gcode = `; {${"(".repeat(20_000)}1${")".repeat(20_000)}}\n`;
  entries[key] = strToU8(JSON.stringify(config));
  mkdirSync(repositoryRoot + FOLDER, { recursive: true });
  writeFileSync(`${repositoryRoot}${FOLDER}${name}.3mf`, zipSync(entries));
  return `${FOLDER}${name}.3mf`;
}
async function crashEngine(page: Page) {
  await page.clock.resume();
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate" }).click();
  const dialog = page.getByRole("alertdialog", { name: "Slicing engine failed" });
  await expect(dialog).toBeVisible({ timeout: 120_000 });
  return dialog;
}
async function restart(page: Page) {
  await page.getByRole("button", { name: "Restart engine" }).click();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
}
const positionX = async (page: Page) => {
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  return page.getByRole("textbox", { name: "Position X", exact: true });
};
test("(v) without a backup the restarted engine reopens the file", async ({ page }) => {
  test.setTimeout(240_000);
  await open(page, false, `${repositoryRoot}${overflowing("no-backup")}`);
  await expect
    .poll(() => page.evaluate(async () => (await indexedDB.databases()).some((db) => db.name === "ares-backup")))
    .toBe(true);
  expect(await stored(page)).toEqual([0, 0]);
  const dialog = await crashEngine(page);
  await expect(dialog).toContainText("Restarting the engine reopens no-backup.3mf from the original file");
  await dialog.screenshot({ path: `${repositoryRoot}${FOLDER}no-backup.png` });
  await restart(page);
  await expect(page.locator(".titlebar-title")).toHaveText("no-backup.3mf - Ares");
});
test("(w) the restarted engine brings the last backup back without a question", async ({ page }) => {
  test.setTimeout(240_000);
  await open(page, false, `${repositoryRoot}${overflowing("with-backup")}`);
  const x = await positionX(page);
  await x.fill("120");
  await x.press("Enter");
  await expect(x).toHaveValue("120.00");
  const moved = "120.00";
  await tick(page);
  await expect.poll(async () => (await backupDb(page)).owners.length, { timeout: 30_000 }).toBe(1);
  const crashed = (await backupDb(page)).owners[0].owner;
  const dialog = await crashEngine(page);
  await expect(dialog).toContainText(
    /Restarting the engine restores with-backup\.3mf from the automatic backup of \d\d:\d\d:\d\d; later edits and the undo history are lost\./,
  );
  await dialog.screenshot({ path: `${repositoryRoot}${FOLDER}with-backup.png` });
  await restart(page);
  await expect(page.locator(".titlebar-title")).toHaveText("*with-backup - Ares");
  await expect(await positionX(page)).toHaveValue(moved);
  await expect
    .poll(async () => (await backupDb(page)).owners.map(({ owner }) => owner === crashed), { timeout: 30_000 })
    .toEqual([false]);
});

test("(z) a second crash right after the restore brings the same edits back", async ({ page }) => {
  test.setTimeout(300_000);
  await open(page, false, `${repositoryRoot}${overflowing("twice")}`);
  const x = await positionX(page);
  await x.fill("120");
  await x.press("Enter");
  await expect(x).toHaveValue("120.00");
  await tick(page);
  await expect.poll(async () => (await backupDb(page)).owners.length, { timeout: 30_000 }).toBe(1);
  for (let crash = 0; crash < 2; crash++) {
    await crashEngine(page);
    await restart(page);
    await expect(await positionX(page)).toHaveValue("120.00");
  }
});

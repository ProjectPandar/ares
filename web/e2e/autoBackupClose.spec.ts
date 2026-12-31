import { readFileSync } from "node:fs";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { backupDb, FIXTURE, openBackedUp, repositoryRoot, stored, tick } from "./autoBackupPage";
import { discardProject } from "./projectDrop";

test("(l) New Project with No removes the backup", async ({ page }) => {
  test.setTimeout(120_000);
  await openBackedUp(page);
  await page.clock.resume();
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "New Project", exact: true }).click();
  await discardProject(page);
  await expect.poll(() => stored(page), { timeout: 30_000 }).toEqual([0, 0]);
});

test("(m) opening another project removes the old backup and the new first backup is complete", async ({ page }) => {
  test.setTimeout(120_000);
  await openBackedUp(page);
  await page.clock.resume();
  await page.getByTestId("project-input").setInputFiles({
    name: "Second.3mf",
    mimeType: "model/3mf",
    buffer: readFileSync(repositoryRoot + FIXTURE),
  });
  await discardProject(page);
  await expect(page.locator(".titlebar-title")).toContainText("Second");
  await expect.poll(() => stored(page), { timeout: 30_000 }).toEqual([0, 0]);
  await page.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  const position = page.getByRole("textbox", { name: "Position X", exact: true });
  await position.fill("121");
  await position.press("Enter");
  await tick(page);
  await expect.poll(() => stored(page), { timeout: 30_000 }).toEqual([1, 2]);
  expect((await backupDb(page)).owners[0].origin).toContain("Second");
});

test("(n) opening a damaged file keeps the old project and its backup", async ({ page }) => {
  test.setTimeout(120_000);
  await openBackedUp(page);
  await page.clock.resume();
  const bytes = readFileSync(repositoryRoot + FIXTURE);
  await page.getByTestId("project-input").setInputFiles({
    name: "Broken.3mf",
    mimeType: "model/3mf",
    buffer: bytes.subarray(0, Math.floor(bytes.length / 2)),
  });
  await discardProject(page);
  await expect(page.getByTestId("status")).toContainText("Import failed");
  await expect(page.getByTestId("object-list").getByRole("treeitem")).toHaveCount(4);
  expect(await stored(page)).toEqual([1, 2]);
});

async function nextPage(page: import("@playwright/test").Page) {
  const next = await page.context().newPage();
  await next.goto("/");
  await next.locator(".engine-dot.ready").waitFor({ timeout: 60_000 });
  return next;
}

test("(o) leaving after the browser's question deletes the backup at the next start", async ({ page }) => {
  test.setTimeout(120_000);
  await openBackedUp(page);
  await page.clock.resume();
  page.on("dialog", (dialog) => void dialog.accept());
  const closed = page.waitForEvent("close");
  await page.close({ runBeforeUnload: true });
  await closed;
  const next = await nextPage(page);
  await expect.poll(() => stored(next), { timeout: 30_000 }).toEqual([0, 0]);
  expect(await next.evaluate(() => JSON.parse(localStorage.getItem("ares.backupClosed") ?? "[]"))).toEqual([]);
  await next.close();
});

test("(p) a tab closed without the question keeps its backup", async ({ page }) => {
  test.setTimeout(120_000);
  await openBackedUp(page);
  await page.clock.resume();
  await page.close();
  const next = await nextPage(page);
  await expect.poll(() => stored(next), { timeout: 30_000 }).toEqual([1, 2]);
  expect(await next.evaluate(() => localStorage.getItem("ares.backupClosed"))).toBeNull();
  await next.close();
});

test("(q) a clean project closed without the question deletes its backup", async ({ page }) => {
  test.setTimeout(120_000);
  await openBackedUp(page);
  await page.clock.resume();
  await page
    .getByTestId("viewport")
    .first()
    .click({ position: { x: 10, y: 10 } });
  while ((await page.locator(".titlebar-title").textContent())?.includes("*")) await page.keyboard.press("Control+z");
  await page.close();
  const next = await nextPage(page);
  await expect.poll(() => stored(next), { timeout: 30_000 }).toEqual([0, 0]);
  await next.close();
});

test("(r) leaving after Stay and another input keeps the backup", async ({ page }) => {
  test.setTimeout(120_000);
  await openBackedUp(page);
  await page.clock.resume();
  page.on("dialog", (dialog) => void dialog.dismiss());
  await page.close({ runBeforeUnload: true }).catch(() => undefined);
  await page
    .getByTestId("viewport")
    .first()
    .click({ position: { x: 10, y: 10 } });
  await page.close();
  const next = await nextPage(page);
  await expect.poll(() => stored(next), { timeout: 30_000 }).toEqual([1, 2]);
  await next.close();
});

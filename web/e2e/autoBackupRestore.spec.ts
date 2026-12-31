import { expect, type Page } from "@playwright/test";
import { backupDb, FIXTURE, nextPage, open, openBackedUp, repositoryRoot, stored, tick } from "./autoBackupPage";
import { test } from "./failureDiagnostics";

const question = (page: Page) => page.getByRole("alertdialog", { name: "Ares - Restore" });
const answer = (page: Page, name: "Yes" | "No") => question(page).getByRole("button", { name, exact: true }).click();
async function walls(page: Page) {
  const process = page.getByTestId("process-settings");
  await process.getByRole("tab", { name: "Strength", exact: true }).click();
  return process.getByRole("spinbutton", { name: "wall_loops", exact: true });
}
async function density(page: Page) {
  await page.getByRole("button", { name: "Edit filament 1 settings", exact: true }).click();
  await page.clock.runFor(1_000);
  const dialog = page.getByRole("dialog", { name: "Filament settings", exact: true });
  await dialog.getByRole("tab", { name: "Filament", exact: true }).click();
  await page.clock.runFor(1_000);
  return dialog.getByRole("textbox", { name: "filament_density", exact: true });
}
async function crash(page: Page) {
  const position = await openBackedUp(page);
  const switcher = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await switcher.boundingBox())!;
  await switcher.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  const x = await position.inputValue();
  const first = (await backupDb(page)).owners[0].updatedAt;
  const loops = await walls(page);
  await loops.fill("5");
  await loops.blur();
  const mass = await density(page);
  await mass.fill("1.31");
  await mass.blur();
  await tick(page);
  await expect.poll(async () => (await backupDb(page)).owners[0].updatedAt, { timeout: 30_000 }).toBeGreaterThan(first);
  await page.clock.resume();
  await page.close();
  return x;
}
async function asksNothing(page: Page) {
  await page.getByTestId("import-input").setInputFiles(repositoryRoot + FIXTURE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(question(page)).toHaveCount(0);
}
test("(s) after a crash Yes brings every edit back as a changed project", async ({ page }) => {
  test.setTimeout(180_000);
  const x = await crash(page);
  const next = await nextPage(page);
  next.setDefaultTimeout(20_000);
  await expect(question(next)).toContainText(
    "Previously unsaved items have been detected. Do you want to restore them?",
  );
  await expect(question(next).getByRole("button", { name: "Yes", exact: true })).toBeFocused();
  await next.keyboard.press("Escape");
  await next.keyboard.press("Escape");
  await expect(question(next)).toBeVisible();
  const crashed = (await backupDb(next)).owners[0].owner;
  await answer(next, "Yes");
  await expect(next.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(next.locator(".titlebar-title")).toHaveText("*two-plates - Ares");
  await expect
    .poll(async () => (await backupDb(next)).owners.map(({ owner }) => owner === crashed), { timeout: 30_000 })
    .toEqual([false]);
  expect(await stored(next)).toEqual([1, 2]);
  await next.getByTestId("object-list").getByRole("treeitem").nth(1).click();
  await expect(next.getByRole("textbox", { name: "Position X", exact: true })).toHaveValue(x);
  await expect(await walls(next)).toHaveValue("5");
  await expect(await density(next)).toHaveValue("1.31");
});
test("(s2) a model that was never saved comes back as Untitled and Save asks for a name", async ({ page }) => {
  test.setTimeout(180_000);
  await open(page, false, "tests/parity/cube10.stl");
  await tick(page);
  await expect.poll(async () => (await backupDb(page)).owners.length, { timeout: 30_000 }).toBe(1);
  await page.clock.resume();
  await page.close();
  const next = await nextPage(page);
  next.setDefaultTimeout(20_000);
  await answer(next, "Yes");
  await expect(next.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(next.locator(".titlebar-title")).toHaveText("*Untitled - Ares");
  await next.getByRole("button", { name: "File", exact: true }).click();
  await next.getByRole("menuitem", { name: "Save Project", exact: true }).click();
  await expect(
    next.getByRole("dialog", { name: "Save file as" }).getByRole("textbox", { name: "Project name" }),
  ).toHaveValue("Untitled");
});
test("(t) No deletes the backup and the next start asks nothing", async ({ page }) => {
  test.setTimeout(180_000);
  await crash(page);
  const next = await nextPage(page);
  await answer(next, "No");
  await expect.poll(() => stored(next), { timeout: 30_000 }).toEqual([0, 0]);
  await expect(next.locator(".titlebar-title")).toHaveText("Ares");
  await asksNothing(await nextPage(next));
});
test("(u) the backup of an open page is neither offered nor deleted", async ({ page }) => {
  test.setTimeout(180_000);
  await openBackedUp(page);
  const next = await nextPage(page);
  await asksNothing(next);
  expect(await stored(next)).toEqual([1, 2]);
});
test("(u2) while one page asks, another page does not offer the same backup", async ({ page }) => {
  test.setTimeout(180_000);
  await crash(page);
  const second = await nextPage(page);
  await expect(question(second)).toBeVisible();
  const third = await nextPage(second);
  await asksNothing(third);
  expect(await stored(third)).toEqual([1, 2]);
});

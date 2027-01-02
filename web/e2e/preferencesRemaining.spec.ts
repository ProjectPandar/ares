import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const PROJECT = `${repositoryRoot}tests/parity/orca_cli_ender3.3mf`;
const STL = `${repositoryRoot}tests/parity/cube10.stl`;
const STEP = `${repositoryRoot}crates/ares-core/tests/fixtures/cad/step/security_classification.step`;

const fileButton = (page: Page) => page.getByRole("button", { name: "File", exact: true });
const recentMenu = (page: Page) => page.getByRole("menu", { name: "Recent files", exact: true });
const recentItems = (page: Page) => recentMenu(page).getByRole("menuitem").allTextContents();
async function openRecent(page: Page) {
  await fileButton(page).click();
  await page.getByRole("menuitem", { name: "Recent files", exact: true }).hover();
  await expect(recentMenu(page)).toBeVisible();
}
async function openPreferences(page: Page) {
  await page.keyboard.press("Control+p");
  return page.getByRole("dialog", { name: "Preferences", exact: true });
}

test("Maximum recent files limits the store and trims existing entries", async ({ page }) => {
  test.setTimeout(300_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  const preferences = await openPreferences(page);
  const max = preferences.getByRole("textbox", { name: "Maximum recent files", exact: true });
  await expect(max).toHaveValue("18");
  await expect(max).toHaveAttribute("title", "Maximum count of recent files");
  await max.fill("3");
  await max.press("Enter");
  await max.blur();
  const stored = await page.evaluate(() => JSON.parse(localStorage.getItem("ares.config") ?? "null").preferences);
  expect(stored.maxRecentCount).toBe(3);
  await page.keyboard.press("Escape");

  await page.getByTestId("import-input").setInputFiles(PROJECT);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  for (let index = 1; index <= 3; index += 1) {
    await fileButton(page).click();
    await page.getByRole("menuitem", { name: "Save Project as…", exact: true }).click();
    const dialog = page.getByRole("dialog", { name: "Save file as" });
    await dialog.getByRole("textbox", { name: "Project name" }).fill(`p${index}`);
    const [download] = await Promise.all([
      page.waitForEvent("download"),
      dialog.getByRole("button", { name: "Save", exact: true }).click(),
    ]);
    expect(download.suggestedFilename()).toBe(`p${index}.3mf`);
  }
  await openRecent(page);
  await expect(recentMenu(page).getByRole("menuitem", { name: "p3.3mf", exact: true })).toBeVisible();
  expect(await recentItems(page)).toEqual(["p3.3mf", "p2.3mf", "p1.3mf", "Clear Recent Files"]);
  await page.getByTestId("status").click();
  const reopened = await openPreferences(page);
  const maxAgain = reopened.getByRole("textbox", { name: "Maximum recent files", exact: true });
  await maxAgain.fill("");
  await maxAgain.blur();
  await expect(maxAgain).toHaveValue("3");
  await page.keyboard.press("Escape");
  await openRecent(page);
  expect(await recentItems(page)).toEqual(["p3.3mf", "p2.3mf", "p1.3mf", "Clear Recent Files"]);
  await page.getByTestId("status").click();
  const one = await openPreferences(page);
  const maxOne = one.getByRole("textbox", { name: "Maximum recent files", exact: true });
  await maxOne.fill("1");
  await maxOne.press("Enter");
  await maxOne.blur();
  await page.keyboard.press("Escape");
  await openRecent(page);
  expect(await recentItems(page)).toEqual(["p3.3mf", "Clear Recent Files"]);
});

test("Add STL/STEP files to recent files list adds model copies to the recent store", async ({ page }) => {
  test.setTimeout(300_000);
  await page.addInitScript((config) => {
    localStorage.setItem("ares.config", JSON.stringify({ ...config, preferences: { enableStepMeshSetting: false } }));
  }, FIRST_RUN_CONFIG);
  await page.addInitScript(() => {
    const original = File.prototype.arrayBuffer;
    File.prototype.arrayBuffer = function (this: File) {
      const delay = this.name.endsWith(".step") ? 150 : 0;
      return new Promise<ArrayBuffer>((resolve, reject) => {
        setTimeout(() => original.call(this).then(resolve, reject), delay);
      });
    };
  });
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  const preferences = await openPreferences(page);
  const checkbox = preferences.getByRole("checkbox", { name: "Add STL/STEP files to recent files list", exact: true });
  await expect(checkbox).not.toBeChecked();
  await checkbox.check();
  await page.keyboard.press("Escape");

  await page.getByTestId("import-input").setInputFiles([STEP, STL]);
  const multiple = page.getByRole("dialog", { name: "An object with multiple parts was detected" });
  await expect(multiple).toBeVisible({ timeout: 120_000 });
  await multiple.getByRole("button", { name: "No", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 120_000 });
  await expect(page.getByTestId("object-count")).toHaveText("2");
  await openRecent(page);
  await expect(
    recentMenu(page).getByRole("menuitem", { name: "security_classification.step", exact: true }),
  ).toBeVisible();
  expect(await recentItems(page)).toEqual(["cube10.stl", "security_classification.step", "Clear Recent Files"]);
  await recentMenu(page).getByRole("menuitem", { name: "cube10.stl", exact: true }).click();
  const unsaved = page.getByRole("alertdialog", { name: "Ares - Save", exact: true });
  await expect(unsaved).toBeVisible();
  await unsaved.getByRole("button", { name: "No", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("1");
  await expect(page.getByTestId("object-list")).toContainText("cube10");
  await expect(page.getByTestId("object-list")).not.toContainText("security_classification");
  await expect(page.locator(".titlebar-title")).toContainText("cube10");
});

test("the Keyboard shortcuts Preferences button opens the existing editor", async ({ page }) => {
  test.setTimeout(300_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  const preferences = await openPreferences(page);
  await preferences.getByRole("tab", { name: "Control", exact: true }).click();
  const edit = preferences.getByRole("button", { name: "Edit…", exact: true });
  await expect(edit).toHaveAttribute("title", "Choose the key for each action.");
  await edit.click();
  await expect(page.getByRole("dialog", { name: "Keyboard Shortcuts", exact: true })).toBeVisible();
});

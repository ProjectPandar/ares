import { basename } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { expectNoNewWorkerRequest, installWorkerTraffic } from "./frame";
import { shownTab } from "./shownTab";
import { config, ready, seed } from "./dialog-design/app";
import { test } from "./failureDiagnostics";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const PROJECT = `${repositoryRoot}tests/parity/orca_cli_ender3.3mf`;
const projectName = basename(PROJECT);

const fileButton = (page: Page) => page.getByRole("button", { name: "File", exact: true });
const saveItem = (page: Page, name: string) => page.getByRole("menuitem", { name, exact: true });
const positionX = (page: Page) => page.getByRole("textbox", { name: "Position X", exact: true });
const editObject = async (page: Page, value = 130) => {
  const row = page
    .getByTestId("object-list")
    .getByRole("treeitem", { name: /cube10\.stl/ })
    .first();
  if ((await row.getAttribute("aria-selected")) !== "true") await row.click();
  await positionX(page).fill(String(value));
  await positionX(page).press("Enter");
  await expect(positionX(page)).toHaveValue(`${value}.00`);
};
const undo = async (page: Page) => {
  const before = await shownTab(page).locator(".viewport").getAttribute("data-instances");
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("menuitem", { name: "Undo", exact: true }).click();
  await expect.poll(() => shownTab(page).locator(".viewport").getAttribute("data-instances")).not.toBe(before);
};
const waitReload = async (page: Page) => {
  await expect(page.getByTestId("status")).toHaveText("Loading model…", { timeout: 30_000 });
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("workspace")).not.toHaveAttribute("inert");
};
const openProject = async (page: Page) => {
  await page.getByTestId("import-input").setInputFiles(PROJECT);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
};
const menuItem = async (page: Page) => {
  await fileButton(page).click();
  return saveItem(page, "Save Project");
};

test("Save, Save As, dirty title and the unsaved-project question follow the original", async ({ page }) => {
  test.setTimeout(90_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await openProject(page);
  const title = page.locator(".titlebar-title");
  await expect(title).toHaveText(`${projectName} - Ares`);
  const cleanSave = await menuItem(page);
  await expect(cleanSave).toHaveAttribute("aria-disabled", "true");
  await expect(saveItem(page, "Save Project as…")).not.toHaveAttribute("aria-disabled", "true");
  await page.keyboard.press("Escape");

  await editObject(page);
  await expect(title).toHaveText(`*${projectName} - Ares`);
  const save = await menuItem(page);
  await expect(save).not.toHaveAttribute("aria-disabled", "true");
  const [first] = await Promise.all([page.waitForEvent("download"), save.click()]);
  expect(first.suggestedFilename()).toBe(projectName);
  await expect(title).toHaveText(`${projectName} - Ares`);
  const savedClean = await menuItem(page);
  await expect(savedClean).toHaveAttribute("aria-disabled", "true");
  await expect(saveItem(page, "Save Project as…")).toBeEnabled();
  await saveItem(page, "Save Project as…").click();
  const saveAs = page.getByRole("dialog", { name: "Save file as" });
  await expect(saveAs).toBeVisible();
  await saveAs.getByRole("textbox", { name: "Project name" }).fill("Renamed Project");
  const [second] = await Promise.all([
    page.waitForEvent("download"),
    saveAs.getByRole("button", { name: "Save", exact: true }).click(),
  ]);
  expect(second.suggestedFilename()).toBe("Renamed Project.3mf");
  await expect(title).toHaveText("Renamed Project - Ares");
  await editObject(page, 140);
  await expect(title).toHaveText("*Renamed Project - Ares");
  // A dirty project asks before New Project; Cancel keeps it, and Remember my choice skips the next question.
  await fileButton(page).click();
  await saveItem(page, "New Project").click();
  const question = page.getByRole("alertdialog", { name: "Ares - Save" });
  await expect(question).toContainText(
    "The current project has unsaved changes. Would you like to save before continuing?",
  );
  await question.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(question).toHaveCount(0);
  await expect(title).toHaveText("*Renamed Project - Ares");
  await fileButton(page).click();
  await saveItem(page, "New Project").click();
  await question.getByRole("checkbox", { name: "Remember my choice." }).check();
  await question.getByRole("button", { name: "No", exact: true }).click();
  await expect(question).toHaveCount(0);
  await expect(title).toHaveText("Ares");
  await expect(page.getByText("No objects", { exact: true })).toBeVisible();
  // The remembered "No" skips the question on the next dirty New Project.
  await openProject(page);
  await editObject(page);
  await fileButton(page).click();
  await saveItem(page, "New Project").click();
  await expect(question).toHaveCount(0);
  await expect(title).toHaveText("Ares");
});

test("Yes in the unsaved-project question downloads first, and Open asks too", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await openProject(page);
  await editObject(page);
  await page.getByTestId("project-input").setInputFiles(PROJECT);
  const question = page.getByRole("alertdialog", { name: "Ares - Save" });
  await expect(question).toBeVisible();
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    question.getByRole("button", { name: "Yes", exact: true }).click(),
  ]);
  expect(download.suggestedFilename()).toBe(projectName);
  await waitReload(page);
  await expect(page.locator(".titlebar-title")).toHaveText(`${projectName} - Ares`);
  await editObject(page);
  await page.getByTestId("project-input").setInputFiles(PROJECT);
  await expect(question).toBeVisible();
  await question.getByRole("button", { name: "No", exact: true }).click();
  await expect(question).toHaveCount(0);
  await waitReload(page);
  await expect(page.locator(".titlebar-title")).toHaveText(`${projectName} - Ares`);
});

test("beforeunload prevents leaving only while the project is dirty", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  const beforeUnload = () =>
    page.evaluate(() => {
      const event = new Event("beforeunload", { cancelable: true });
      window.dispatchEvent(event);
      return event.defaultPrevented;
    });
  await openProject(page);
  expect(await beforeUnload()).toBe(false);
  await editObject(page);
  expect(await beforeUnload()).toBe(true);
});

test("beforeunload prevents leaving when only a preset has unsaved changes", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  const beforeUnload = () =>
    page.evaluate(() => {
      const event = new Event("beforeunload", { cancelable: true });
      window.dispatchEvent(event);
      return event.defaultPrevented;
    });
  await openProject(page);
  expect(await beforeUnload()).toBe(false);
  const layerHeight = page.getByRole("textbox", { name: "layer_height", exact: true });
  await layerHeight.fill("0.3");
  await layerHeight.press("Enter");
  await expect(layerHeight).toHaveValue("0.3");
  expect(await beforeUnload()).toBe(true);
});

test("an empty plate keeps the dirty title and Save, and skips the close question", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await openProject(page);
  await editObject(page);
  await expect(page.locator(".titlebar-title")).toHaveText(`*${projectName} - Ares`);
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("menuitem", { name: "Delete All", exact: true }).click();
  await expect(page.locator(".titlebar-title")).toHaveText(`*${projectName} - Ares`);
  const save = await menuItem(page);
  await expect(save).not.toHaveAttribute("aria-disabled", "true");
  await expect(saveItem(page, "Save Project as…")).toBeEnabled();
  await saveItem(page, "New Project").click();
  await expect(page.getByRole("alertdialog", { name: "Ares - Save" })).toHaveCount(0);
  await expect(page.locator(".titlebar-title")).toHaveText("Ares");
});

test("undo returns to the opened and saved states and undo plus edits stays changed", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await openProject(page);
  await editObject(page, 130);
  await expect(page.locator(".titlebar-title")).toHaveText(`*${projectName} - Ares`);
  await undo(page);
  await expect(page.locator(".titlebar-title")).toHaveText(`${projectName} - Ares`);
  await expect(await menuItem(page)).toHaveAttribute("aria-disabled", "true");
  await page.getByTestId("status").click();

  await editObject(page, 130);
  await editObject(page, 140);
  await editObject(page, 150);
  const save = await menuItem(page);
  const [download] = await Promise.all([page.waitForEvent("download"), save.click()]);
  expect(download.suggestedFilename()).toBe(projectName);
  await expect(page.locator(".titlebar-title")).toHaveText(`${projectName} - Ares`);
  await undo(page);
  await expect(positionX(page)).toHaveValue("140.00");
  await expect(page.locator(".titlebar-title")).toHaveText(`*${projectName} - Ares`);
  await undo(page);
  await expect(positionX(page)).toHaveValue("130.00");
  await expect(page.locator(".titlebar-title")).toHaveText(`*${projectName} - Ares`);
  await editObject(page, 160);
  await editObject(page, 170);
  await expect(page.locator(".titlebar-title")).toHaveText(`*${projectName} - Ares`);
  await expect(await menuItem(page)).not.toHaveAttribute("aria-disabled", "true");
});

test("an imported STL is changed, Save asks for the name and New Project asks", async ({ page }) => {
  await seed(page, config("light"));
  await ready(page);
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}tests/parity/cube10.stl`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.locator(".titlebar-title")).toHaveText("*cube10 - Ares");
  const save = await menuItem(page);
  await expect(save).not.toHaveAttribute("aria-disabled", "true");
  await save.click();
  const dialog = page.getByRole("dialog", { name: "Save file as" });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(page.locator(".titlebar-title")).toHaveText("*cube10 - Ares");
  await page.getByRole("button", { name: "File", exact: true }).click();
  await saveItem(page, "New Project").click();
  const question = page.getByRole("alertdialog", { name: "Ares - Save" });
  await expect(question).toBeVisible();
  await question.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(page.locator(".titlebar-title")).toHaveText("*cube10 - Ares");
  await (await menuItem(page)).click();
  await dialog.getByRole("textbox", { name: "Project name" }).fill("Imported Cube");
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    dialog.getByRole("button", { name: "Save", exact: true }).click(),
  ]);
  expect(download.suggestedFilename()).toBe("Imported Cube.3mf");
  await expect(page.locator(".titlebar-title")).toHaveText("Imported Cube - Ares");
  await expect(await menuItem(page)).toHaveAttribute("aria-disabled", "true");
});

test("Ctrl+S saves only a changed project and Ctrl+Shift+S asks for the name on a clean project", async ({ page }) => {
  await installWorkerTraffic(page);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await openProject(page);
  const downloads: string[] = [];
  page.on("download", (download) => downloads.push(download.suggestedFilename()));
  await expectNoNewWorkerRequest(
    page,
    () => page.keyboard.press("Control+s"),
    "Ctrl+S on a clean project posts no worker request",
  );
  expect(downloads).toEqual([]);
  await expect(page.locator(".titlebar-title")).toHaveText(`${projectName} - Ares`);

  await page.keyboard.press("Control+Shift+s");
  const dialog = page.getByRole("dialog", { name: "Save file as" });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("textbox", { name: "Project name" }).fill("Shortcut Save");
  const [fromShortcut] = await Promise.all([
    page.waitForEvent("download"),
    dialog.getByRole("button", { name: "Save", exact: true }).click(),
  ]);
  expect(fromShortcut.suggestedFilename()).toBe("Shortcut Save.3mf");
  await expect(page.locator(".titlebar-title")).toHaveText("Shortcut Save - Ares");

  await editObject(page);
  await expect(page.locator(".titlebar-title")).toHaveText("*Shortcut Save - Ares");
  const [saved] = await Promise.all([page.waitForEvent("download"), page.keyboard.press("Control+s")]);
  expect(saved.suggestedFilename()).toBe("Shortcut Save.3mf");
  await expect(page.locator(".titlebar-title")).toHaveText("Shortcut Save - Ares");
});

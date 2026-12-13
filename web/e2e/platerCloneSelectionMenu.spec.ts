import { mkdirSync, readFileSync, rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/plater-clone-selection-menu/", import.meta.url));
const single = "tests/parity/planar-cut/clone-single.3mf";

type Probe = { objects: { instances: { matrix: number[] }[] }[] };

const translations = async (page: Page) => {
  const probe = JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!) as Probe;
  return probe.objects.map(({ instances }) => instances.map(({ matrix }) => [matrix[12], matrix[13], matrix[14]]));
};

async function loadFixture(page: Page, fixture: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${fixture}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

const objectRows = (page: Page) => page.getByTestId("object-list").getByRole("treeitem");

async function openMenu(page: Page, row: number) {
  const target = objectRows(page).nth(row);
  await target.click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu).toBeVisible();
  return menu;
}

async function sliceDownload(page: Page, info: TestInfo, name: string) {
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code" }).click(),
  ]);
  const path = info.outputPath(name);
  await download.saveAs(path);
  return readFileSync(path);
}

test.beforeEach(async () => {
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
});

// The object menu's "Clone" item (GUI_Factories.cpp:2375-2385 ->
// Plater::clone_selection, Plater.cpp:22529-22535 -> CloneDialog.cpp):
// the count spin is 1..1000 starting at 1 and the auto-arrange
// checkbox defaults on (AppConfig.cpp:512-513). One undo snapshot
// covers every copy, so a single Ctrl+Z removes them all and returns
// to the control G-code, as the dialog's cancel path does upstream
// (CloneDialog.cpp:109-112).
test("Clone through the menu dialog and one undo removes every clone", async ({ page }, info) => {
  test.setTimeout(300_000);
  await loadFixture(page, single);
  const control = await sliceDownload(page, info, "control.gcode");
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  const before = await translations(page);
  expect(before).toHaveLength(1);
  const rowsBefore = await objectRows(page).count();

  const menu = await openMenu(page, 1);
  await menu.getByRole("menuitem", { name: /Clone/ }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toBeVisible();
  const count = dialog.getByLabel("Number of copies:");
  await expect(count).toHaveValue("1");
  const arrange = dialog.getByLabel(/Auto arrange plate after cloning/);
  await expect(arrange).toBeChecked();

  await count.fill("0");
  await expect(dialog.getByRole("button", { name: "OK", exact: true })).toBeDisabled();
  await count.fill("1001");
  await expect(dialog.getByRole("button", { name: "OK", exact: true })).toBeDisabled();
  await count.fill("2");
  await arrange.uncheck();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toBeHidden();

  await expect.poll(async () => objectRows(page).count()).toBe(rowsBefore + 2);
  const after = await translations(page);
  expect(after).toHaveLength(3);
  expect(after[0]).toEqual(before[0]);
  expect(after[1]).not.toEqual(before[0]);
  expect(after[2]).not.toEqual(after[1]);

  const cloned = await sliceDownload(page, info, "cloned.gcode");
  expect(cloned.equals(control)).toBe(false);

  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(async () => objectRows(page).count()).toBe(rowsBefore);
  const undone = await sliceDownload(page, info, "undone.gcode");
  expect(undone.equals(control)).toBe(true);
});

// Ctrl+K (Shortcut::CloneSelected, Shortcuts.cpp:86) reaches the same
// Clone dialog from the scene for the selected object; cancelling it
// leaves the model unchanged.
test("Ctrl+K opens the Clone dialog and Cancel leaves the model unchanged", async ({ page }) => {
  test.setTimeout(180_000);
  await loadFixture(page, single);
  const before = await translations(page);
  await objectRows(page).nth(1).click();
  await page.keyboard.press("Control+k");
  const dialog = page.getByRole("dialog");
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel("Number of copies:")).toHaveValue("1");
  await expect(dialog.getByLabel(/Auto arrange plate after cloning/)).toBeChecked();
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toBeHidden();
  expect(await translations(page)).toEqual(before);
});

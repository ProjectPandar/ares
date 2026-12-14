import { mkdirSync, readFileSync, rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/plater-printable-auto-drop-menu/", import.meta.url));
const grounded = "tests/parity/planar-cut/align-front-two-objects.3mf";
const floating = "tests/parity/planar-cut/printable-auto-drop-floating-one.3mf";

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

/** The row's class once it settles (undo/redo and key toggles round-trip through the worker). */
const pollClass = async (page: Page, row: number, pattern: RegExp, negate = false) => {
  const probe = expect.poll(async () => (await objectRows(page).nth(row).getAttribute("class")) ?? "", {
    timeout: 30_000,
  });
  await (negate ? probe.not.toMatch(pattern) : probe.toMatch(pattern));
};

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

// The object menu's "Printable" check item
// (GUI_Factories.cpp:998-1025 -> ObjectList::toggle_printable_state,
// GUI_ObjectList.cpp:7172-7227) and "Auto Drop" check item
// (GUI_Factories.cpp:1027-1042 -> ObjectList::toggle_auto_drop,
// GUI_ObjectList.cpp:7229-7266): each toggle is one undo step, and
// undoing returns to the control G-code. The V shortcut reaches the
// same toggle body from the 3D scene (Shortcuts.cpp:91,
// GLCanvas3D.cpp:4231, Plater.cpp:8105).
test("Printable toggles through the menu and undo restores the control G-code", async ({ page }, info) => {
  test.setTimeout(300_000);
  await loadFixture(page, grounded);
  const control = await sliceDownload(page, info, "control.gcode");

  const menu = await openMenu(page, 1);
  const printable = menu.getByRole("menuitemcheckbox", { name: /Printable/ });
  const autoDrop = menu.getByRole("menuitemcheckbox", { name: /Auto Drop/ });
  await expect(printable).toHaveAttribute("aria-checked", "true");
  await expect(autoDrop).toHaveAttribute("aria-checked", "true");
  await printable.click();
  await expect(menu).toHaveCount(0);
  await pollClass(page, 1, /unprintable/);

  const toggled = await sliceDownload(page, info, "unprintable.gcode");
  expect(toggled.equals(control)).toBe(false);

  // Slicing switched to Preview, whose pane carries no undo key binding;
  // back on Prepare the same Ctrl+Z undoes the toggle.
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await page.keyboard.press("ControlOrMeta+z");
  await pollClass(page, 1, /unprintable/, true);
  const undone = await sliceDownload(page, info, "undone.gcode");
  expect(undone.equals(control)).toBe(true);

  // V toggles printable for the selected object (same toggle body). The
  // undo restored the selection, so only a deselected row needs a click
  // (clicking a selected row would toggle it off).
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  if ((await objectRows(page).nth(1).getAttribute("aria-selected")) !== "true") await objectRows(page).nth(1).click();
  await page.keyboard.press("v");
  await pollClass(page, 1, /unprintable/);
  await page.keyboard.press("v");
  await pollClass(page, 1, /unprintable/, true);

  // Auto Drop off leaves a grounded object in place; undo restores it.
  const before = await translations(page);
  const reopened = await openMenu(page, 1);
  const autoDropItem = reopened.getByRole("menuitemcheckbox", { name: /Auto Drop/ });
  await expect(autoDropItem).toHaveAttribute("aria-checked", "true");
  await autoDropItem.click();
  await expect(reopened).toHaveCount(0);
  expect(await translations(page)).toEqual(before);
  const afterOff = await openMenu(page, 1);
  await expect(afterOff.getByRole("menuitemcheckbox", { name: /Auto Drop/ })).toHaveAttribute("aria-checked", "false");
  await page.keyboard.press("Escape");
  await page.keyboard.press("ControlOrMeta+z");
  const afterUndo = await openMenu(page, 1);
  await expect(afterUndo.getByRole("menuitemcheckbox", { name: /Auto Drop/ })).toHaveAttribute("aria-checked", "true");
  await page.keyboard.press("Escape");
});

// Object-menu Auto-Drop on the floating Drop fixture: enabling grounds
// the object (ensure_on_bed, Model.cpp:1896-1921); undo lifts it back.
test("Auto Drop on through the menu grounds a floating object and undo lifts it back", async ({ page }) => {
  test.setTimeout(180_000);
  await loadFixture(page, floating);
  const before = await translations(page);

  const menu = await openMenu(page, 1);
  const autoDrop = menu.getByRole("menuitemcheckbox", { name: /Auto Drop/ });
  await expect(autoDrop).toHaveAttribute("aria-checked", "false");
  await autoDrop.click();
  await expect(menu).toHaveCount(0);
  await expect.poll(() => translations(page)).not.toEqual(before);
  const groundedTranslations = await translations(page);

  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(() => translations(page)).toEqual(before);
  expect(groundedTranslations).not.toEqual(before);
});

// Multi-object menu setters (GUI_Factories.cpp:2239-2240 ->
// Selection::set_printable Selection.cpp:606-635 and
// Selection::set_auto_drop Selection.cpp:658-685): with mixed states
// the check shows off and one pick sets every selected object on.
test("Multi-object Printable and Auto Drop setters apply over mixed states", async ({ page }) => {
  test.setTimeout(180_000);
  await loadFixture(page, grounded);

  // Object 0 unprintable through the single-object menu.
  const single = await openMenu(page, 1);
  await single.getByRole("menuitemcheckbox", { name: /Printable/ }).click();
  await expect(single).toHaveCount(0);
  await expect(objectRows(page).nth(1)).toHaveClass(/unprintable/);

  // Select both objects and open the multi-object menu.
  await objectRows(page).nth(1).click();
  await page.keyboard.down("Control");
  await objectRows(page).nth(2).click();
  await page.keyboard.up("Control");
  const menu = await openMenu(page, 1);
  const printable = menu.getByRole("menuitemcheckbox", { name: /Printable/ });
  await expect(printable).toHaveAttribute("aria-checked", "false");
  await printable.click();
  await expect(menu).toHaveCount(0);
  await expect(objectRows(page).nth(1)).not.toHaveClass(/unprintable/);
  await expect(objectRows(page).nth(2)).not.toHaveClass(/unprintable/);
});

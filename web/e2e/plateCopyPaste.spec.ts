// Clipboard copy, cut, paste and group clone on the plater
// (Selection.cpp:2107-2186, :3293-3362; Plater.cpp:22497-22526; see
// docs/architecture/web-plate-copy-paste.md).
import { mkdirSync, readFileSync, rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/plate-copy-paste/", import.meta.url));
const SINGLE = "tests/parity/planar-cut/clone-single.3mf";
const TWO_OBJECTS = "tests/parity/planar-cut/align-front-two-objects.3mf";
const TWO_INSTANCE = "tests/parity/planar-cut/clone-two-instance.3mf";
const COMBINED = "tests/parity/byobject-perobject-multi-copy-brim/combined-brim.3mf";
const TWO_PLATES = "tests/parity/custom-gcode-overview/two-plates.3mf";
const ctrl = "ControlOrMeta";

const rows = (page: Page) => page.getByTestId("object-list").getByRole("treeitem");

async function load(page: Page, fixture: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${fixture}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

/** World translations of every instance of every object, in scene order. */
async function translations(page: Page) {
  const probe = JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!) as {
    objects: { instances: { matrix: number[] }[] }[];
  };
  return probe.objects.map(({ instances }) => instances.map(({ matrix }) => [matrix[12], matrix[13], matrix[14]]));
}

async function editMenu(page: Page, item: string) {
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  const menu = page.getByRole("menu", { name: "Edit" });
  await expect(menu).toBeVisible();
  await menu.getByRole("menuitem", { name: item, exact: true }).click();
}

async function expandInstances(page: Page) {
  const objectRow = rows(page).nth(1);
  if ((await objectRow.getAttribute("aria-expanded")) !== "true")
    await objectRow.getByRole("button", { name: "Toggle parts" }).click();
  await expect(rows(page).filter({ hasText: "Instance 2" })).toBeVisible();
}

async function saveProject(page: Page, path: string) {
  await page.getByRole("link", { name: "Prepare" }).click();
  await page.getByRole("button", { name: "File", exact: true }).click();
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("menuitem", { name: "Save Project", exact: true }).click(),
  ]);
  await download.saveAs(path);
  return path;
}

test.beforeEach(() => {
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
});

test("Ctrl+K clones two selected objects as one group, and one undo removes them", async ({ page }) => {
  test.setTimeout(240_000);
  await load(page, TWO_OBJECTS);
  await expect(rows(page)).toHaveCount(3); // Plate 1 and its two objects
  await rows(page).nth(1).click();
  await rows(page)
    .nth(2)
    .click({ modifiers: ["Control"] });
  await page.keyboard.press(`${ctrl}+k`);
  const dialog = page.getByRole("dialog");
  await expect(dialog).toBeVisible();
  await dialog.getByLabel(/Auto arrange plate after cloning/).uncheck();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toBeHidden();

  // The group shifts by bbox_all's Y size (44) from its nearest empty start cell (80, 50);
  // object 1 keeps its (120, 30) offset from object 0 (Selection.cpp:3303-3335).
  await expect.poll(() => translations(page)).toEqual([[[80, 50, 6]], [[200, 80, 6]], [[80, 94, 6]], [[200, 124, 6]]]);
  // Clone Selected (Edit menu) and Ctrl+K share the same selection rule; the clone leaves
  // the pasted objects selected and the Edit menu offers Clone Selected.
  await expect(rows(page).nth(3)).toHaveAttribute("aria-selected", "true");
  await expect(rows(page).nth(4)).toHaveAttribute("aria-selected", "true");
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await page.keyboard.press(`${ctrl}+z`);
  await expect.poll(() => translations(page)).toHaveLength(2);
  await page.keyboard.press(`${ctrl}+y`);
  await expect.poll(() => translations(page)).toHaveLength(4);
});

test("Copy, Paste and Cut work from the keys and the Edit menu, with one snapshot each", async ({ page }) => {
  test.setTimeout(240_000);
  await load(page, SINGLE);
  await rows(page).nth(1).click();
  await editMenu(page, "Copy");
  await expect.poll(() => translations(page)).toHaveLength(1); // copy is no edit and takes no snapshot
  await page.keyboard.press(`${ctrl}+v`);
  // Single arm: source cell (80, 50) is held, next cell (80, 35) is chosen.
  await expect.poll(() => translations(page)).toEqual([[[80, 50, 6]], [[80, 35, 6]]]);
  await page.keyboard.press(`${ctrl}+z`);
  await expect.poll(() => translations(page)).toHaveLength(1);
  await page.keyboard.press(`${ctrl}+y`);
  await expect.poll(() => translations(page)).toHaveLength(2);

  await rows(page).nth(1).click();
  await page.keyboard.press(`${ctrl}+x`);
  await expect.poll(() => translations(page)).toEqual([[[80, 35, 6]]]);
  await page.keyboard.press(`${ctrl}+v`);
  // The remaining object at (80, 35) does not hold the clipboard's start cell (80, 50).
  await expect.poll(() => translations(page)).toEqual([[[80, 35, 6]], [[80, 50, 6]]]);

  await editMenu(page, "Clone Selected");
  const dialog = page.getByRole("dialog");
  await expect(dialog).toBeVisible();
  await dialog.getByLabel(/Auto arrange plate after cloning/).uncheck();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect.poll(() => translations(page)).toHaveLength(3);
});

test("Ctrl+C and Ctrl+V in the same tick paste the copied object", async ({ page }) => {
  test.setTimeout(240_000);
  await load(page, SINGLE);
  await rows(page).nth(1).click();
  await page.evaluate(() => {
    for (const key of ["c", "v"])
      document.body.dispatchEvent(
        new KeyboardEvent("keydown", {
          key,
          code: `Key${key.toUpperCase()}`,
          ctrlKey: true,
          bubbles: true,
          cancelable: true,
        }),
      );
  });
  await expect.poll(() => translations(page)).toEqual([[[80, 50, 6]], [[80, 35, 6]]]);
  await expect(rows(page).nth(2)).toHaveAttribute("aria-selected", "true");
});

test("Ctrl+X and Ctrl+V in the same tick paste only the cut object and select it", async ({ page }) => {
  test.setTimeout(240_000);
  await load(page, TWO_OBJECTS);
  await expect(rows(page)).toHaveCount(3);
  await rows(page).nth(2).click();
  await page.evaluate(() => {
    for (const key of ["x", "v"])
      document.body.dispatchEvent(
        new KeyboardEvent("keydown", {
          key,
          code: `Key${key.toUpperCase()}`,
          ctrlKey: true,
          bubbles: true,
          cancelable: true,
        }),
      );
  });
  await expect.poll(async () => (await translations(page)).length).toBe(2);
  await expect(rows(page)).toHaveCount(3);
  await expect(rows(page).nth(1)).toHaveAttribute("aria-selected", "false");
  await expect(rows(page).nth(2)).toHaveAttribute("aria-selected", "true");
});

test("two fast Ctrl+V paste two objects and select only the second", async ({ page }) => {
  test.setTimeout(240_000);
  await load(page, SINGLE);
  await rows(page).nth(1).click();
  await page.keyboard.press(`${ctrl}+c`);
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  const menu = page.getByRole("menu", { name: "Edit" });
  await expect(menu.getByRole("menuitem", { name: "Paste", exact: true })).toBeEnabled();
  await page.keyboard.press("Escape");
  await page.evaluate(() => {
    for (let index = 0; index < 2; index++)
      document.body.dispatchEvent(
        new KeyboardEvent("keydown", { key: "v", code: "KeyV", ctrlKey: true, bubbles: true, cancelable: true }),
      );
  });
  await expect.poll(() => translations(page)).toHaveLength(3);
  await expect(rows(page)).toHaveCount(4);
  await expect(rows(page).nth(2)).toHaveAttribute("aria-selected", "false");
  await expect(rows(page).nth(3)).toHaveAttribute("aria-selected", "true");
});

test("Ctrl+X cuts one selected instance of a two-instance object and Paste restores only it", async ({ page }) => {
  test.setTimeout(240_000);
  await load(page, TWO_INSTANCE);
  await expandInstances(page);
  await rows(page).filter({ hasText: "Instance 2" }).click();
  await page.keyboard.press(`${ctrl}+x`);
  await expect.poll(() => translations(page)).toEqual([[[80, 50, 6]]]);
  await page.keyboard.press(`${ctrl}+v`);
  await expect.poll(() => translations(page)).toEqual([[[80, 50, 6]], [[200, 80, 6]]]);
});

test("Delete Selected removes only the selected instance from the menu and the key", async ({ page }) => {
  test.setTimeout(240_000);
  // combined-brim.3mf: object 0 has two instances, object 1 one. Selecting copy 2 of object 0
  // and object 1 must keep copy 1 of object 0, not delete the whole multi-copy object.
  await load(page, COMBINED);
  const selectTwo = async () => {
    await expandInstances(page);
    await rows(page).filter({ hasText: "Instance 2" }).click();
    await rows(page)
      .filter({ hasText: "cube10.stl" })
      .nth(1)
      .click({ modifiers: ["Control"] });
  };
  const counts = async () => {
    const all = await translations(page);
    return [all.length, all[0]?.length ?? 0];
  };
  await selectTwo();
  await editMenu(page, "Delete Selected");
  await expect.poll(counts).toEqual([1, 1]);
  await page.keyboard.press(`${ctrl}+z`);
  await expect.poll(counts).toEqual([2, 2]);
  await selectTwo();
  await page.keyboard.press("Delete");
  await expect.poll(counts).toEqual([1, 1]);
});

test("Ctrl+C and Ctrl+X leave a non-collapsed text selection to the browser", async ({ page }) => {
  test.setTimeout(240_000);
  await load(page, SINGLE);
  await rows(page).nth(1).click();
  await page.evaluate(() => {
    const status = document.querySelector('[data-testid="status"]') as HTMLElement;
    status.style.userSelect = "text";
    const range = document.createRange();
    range.selectNodeContents(status);
    const selection = window.getSelection()!;
    selection.removeAllRanges();
    selection.addRange(range);
  });
  await expect
    .poll(() =>
      page.evaluate(() => {
        const selection = window.getSelection();
        return !!selection && !selection.isCollapsed && selection.toString().length > 0;
      }),
    )
    .toBe(true);
  await page.keyboard.press(`${ctrl}+c`);
  await page.keyboard.press(`${ctrl}+x`);
  await expect.poll(() => translations(page)).toEqual([[[80, 50, 6]]]);
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await expect(
    page.getByRole("menu", { name: "Edit" }).getByRole("menuitem", { name: "Paste", exact: true }),
  ).toBeDisabled();
  await page.keyboard.press("Escape");
  await page.evaluate(() => window.getSelection()!.removeAllRanges());
  await page.keyboard.press(`${ctrl}+c`);
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await expect(
    page.getByRole("menu", { name: "Edit" }).getByRole("menuitem", { name: "Paste", exact: true }),
  ).toBeEnabled();
  await page.keyboard.press("Escape");
  await page.keyboard.press(`${ctrl}+v`);
  await expect.poll(() => translations(page)).toEqual([[[80, 50, 6]], [[80, 35, 6]]]);
});

test("the clipboard survives opening another project", async ({ page }) => {
  test.setTimeout(240_000);
  await load(page, SINGLE);
  await rows(page).nth(1).click();
  await page.keyboard.press(`${ctrl}+c`);
  await expect.poll(() => translations(page)).toHaveLength(1);
  await page.getByTestId("project-input").setInputFiles(`${repositoryRoot}${SINGLE}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect.poll(() => translations(page)).toHaveLength(1);
  await page.keyboard.press(`${ctrl}+v`);
  await expect.poll(() => translations(page)).toEqual([[[80, 50, 6]], [[80, 35, 6]]]);
});

test("Paste on plate 2 lands at its centre and the saved project lists it on plate 2", async ({ page }) => {
  test.setTimeout(240_000);
  await load(page, TWO_PLATES);
  await rows(page).nth(1).click();
  await page.keyboard.press(`${ctrl}+c`);
  await rows(page).nth(2).locator(".object-name").click();
  await expect(rows(page).nth(2)).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press(`${ctrl}+v`);
  // Plate 2 origin 264 + centre 110; z grounded to the cube's bed offset 5.
  await expect.poll(() => translations(page)).toEqual([[[110, 110, 5]], [[374, 110, 5]], [[374, 110, 5]]]);

  const saved = await saveProject(page, `${artifacts}plate-two.3mf`);
  const settings = strFromU8(unzipSync(readFileSync(saved))["Metadata/model_settings.config"]);
  const plates = settings.match(/<plate>[\s\S]*?<\/plate>/g) ?? [];
  expect(plates).toHaveLength(2);
  expect(plates[0]).not.toContain('value="4"');
  expect(plates[1]).toContain('<metadata key="object_id" value="4"/>');
});

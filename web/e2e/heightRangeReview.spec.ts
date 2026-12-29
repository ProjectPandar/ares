// Follow-up checks for the height range panel: blur commits, clipboard precedence, stale
// selection clearing, gizmo closing and the core add plan keeping redo.
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const root = fileURLToPath(new URL("../../", import.meta.url));
const baseline = `${root}tests/parity/object-layer-ranges/baseline.3mf`;
const twoOverhangs = `${root}tests/parity/prepare-object-support/two-overhangs.3mf`;

const status = (page: Page) => page.getByTestId("status");
const tree = (page: Page) => page.getByTestId("object-list");
const panel = (page: Page) => page.getByTestId("object-layers-panel");
const rangeRows = (page: Page) => page.getByTestId("layer-range-row");
const row = (page: Page, range: string) => page.locator(`[data-testid="object-layer-row"][data-range="${range}"]`);
const viewport = (page: Page) => shownTab(page).getByTestId("viewport");
const gizmoButton = (page: Page, name: string) =>
  page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name, exact: true });

async function open(page: Page, file: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(file);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function addRange(page: Page, objectName: string) {
  await tree(page).getByText(objectName, { exact: true }).click({ button: "right" });
  await page
    .getByRole("menu", { name: "Object menu" })
    .getByRole("menuitem", { name: "Height Range Modifier" })
    .click();
  await expect(panel(page)).toBeVisible();
}

async function editMenu(page: Page, name: "Copy" | "Paste") {
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  const item = page.getByRole("menuitem", { name, exact: true });
  await expect(item).toBeEnabled();
  await item.click();
}

async function blurPanel(page: Page) {
  await panel(page).locator(".object-layer-title").first().click();
}

test("blurring an edited range onto another row's remove commits the draft first", async ({ page }) => {
  test.setTimeout(120_000);
  await open(page, baseline);
  await addRange(page, "boundary.stl");
  await row(page, "0:2").getByTestId("range-add").click();
  await expect(rangeRows(page)).toHaveCount(2);
  const min = row(page, "0:2").getByTestId("range-min");
  await min.fill("0.5");
  await row(page, "2:4").getByTestId("range-remove").click();
  await expect(rangeRows(page)).toHaveCount(1);
  await expect(rangeRows(page).first()).toHaveText("Range 0.50-2.00 (mm)");
  await blurPanel(page);
  await page.keyboard.press("Control+z");
  await expect(rangeRows(page)).toHaveCount(2);
  await expect(rangeRows(page).first()).toHaveText("Range 0.50-2.00 (mm)");
});

test("the last copy decides: ranges paste with no range selection and object copy resets the range cache", async ({
  page,
}) => {
  test.setTimeout(120_000);
  await open(page, twoOverhangs);
  await addRange(page, "Support target");
  await rangeRows(page).first().click();
  await page.keyboard.press("Control+c");
  await tree(page).getByText("Support control", { exact: true }).click();
  await expect(panel(page)).toHaveCount(0);
  await editMenu(page, "Paste");
  await expect(rangeRows(page)).toHaveCount(1);
  await expect(rangeRows(page).first()).toHaveText("Range 0.00-2.00 (mm)");
  // Paste ranges is one "Paste From Clipboard" undo step.
  await blurPanel(page);
  await page.keyboard.press("Control+z");
  await expect(panel(page)).toHaveCount(0);
  await page.keyboard.press("Control+y");
  await expect(rangeRows(page)).toHaveCount(1);

  // Copying an object resets the range cache; a later single range copy starts from empty.
  await page.reload();
  await open(page, twoOverhangs);
  await addRange(page, "Support target");
  await row(page, "0:2").getByTestId("range-add").click();
  await expect(rangeRows(page)).toHaveCount(2);
  await rangeRows(page).filter({ hasText: "Range 0.00-2.00 (mm)" }).click();
  await page.keyboard.press("Control+c");
  await tree(page).getByText("Support target", { exact: true }).click();
  await page.keyboard.press("Control+c");
  await tree(page).getByRole("button", { name: "Toggle parts" }).first().click();
  await rangeRows(page).filter({ hasText: "Range 2.00-4.00 (mm)" }).click();
  await page.keyboard.press("Control+c");
  await tree(page).getByText("Support control", { exact: true }).click();
  await editMenu(page, "Paste");
  await expect(panel(page).getByTestId("object-layer-row")).toHaveCount(1);
  await expect(panel(page).getByTestId("object-layer-row")).toHaveAttribute("data-range", "2:4");
});

test("single range copies add up and an object copy pastes even with a Layers row selected", async ({ page }) => {
  test.setTimeout(120_000);
  await open(page, twoOverhangs);
  await addRange(page, "Support target");
  await row(page, "0:2").getByTestId("range-add").click();
  await expect(rangeRows(page)).toHaveCount(2);
  await rangeRows(page).filter({ hasText: "Range 0.00-2.00 (mm)" }).click();
  await page.keyboard.press("Control+c");
  await rangeRows(page).filter({ hasText: "Range 2.00-4.00 (mm)" }).click();
  await page.keyboard.press("Control+c");
  await tree(page).getByText("Support control", { exact: true }).click();
  await editMenu(page, "Paste");
  await expect(rangeRows(page)).toHaveCount(2);

  await page.reload();
  await open(page, twoOverhangs);
  await addRange(page, "Support target");
  await tree(page).getByText("Support target", { exact: true }).click();
  await page.keyboard.press("Control+c");
  // Select the range row after copying the object: the last copy is still the object.
  await tree(page).getByRole("button", { name: "Toggle parts" }).first().click();
  await tree(page).getByTestId("layers-root").click();
  await expect(panel(page)).toBeVisible();
  const before = await tree(page).locator("[data-object-id]").count();
  await editMenu(page, "Paste");
  await expect(tree(page).locator("[data-object-id]")).toHaveCount(before + 1);
  await expect(panel(page)).toHaveCount(0);
});

test("selecting a range row or focusing Min Z closes an open gizmo and other selection clears the range", async ({
  page,
}) => {
  test.setTimeout(120_000);
  await open(page, twoOverhangs);
  await addRange(page, "Support target");
  await expect(viewport(page)).not.toHaveAttribute("data-gizmo");
  await gizmoButton(page, "Move").click();
  await expect(viewport(page)).toHaveAttribute("data-gizmo", /"mode":"move"/);
  await rangeRows(page).first().click();
  await expect(viewport(page)).not.toHaveAttribute("data-gizmo");
  await gizmoButton(page, "Move").click();
  await expect(viewport(page)).toHaveAttribute("data-gizmo", /"mode":"move"/);
  await panel(page).getByTestId("range-min").focus();
  await expect(viewport(page)).not.toHaveAttribute("data-gizmo");

  await tree(page).getByText("Support control", { exact: true }).click();
  await expect(panel(page)).toHaveCount(0);
  await tree(page).getByText("Support target", { exact: true }).click();
  await expect(panel(page)).toHaveCount(0);
  await tree(page).getByRole("button", { name: "Toggle parts" }).first().click();
  await expect(rangeRows(page).first()).toHaveText("Range 0.00-2.00 (mm)");
});

test("a no-room plus keeps the redo stack", async ({ page }) => {
  test.setTimeout(120_000);
  await open(page, baseline);
  await addRange(page, "boundary.stl");
  await row(page, "0:2").getByTestId("range-add").click();
  await expect(rangeRows(page)).toHaveCount(2);
  const max = row(page, "2:4").getByTestId("range-max");
  await max.fill("2.1");
  await max.press("Enter");
  await expect(rangeRows(page).nth(1)).toHaveText("Range 2.00-2.10 (mm)");
  const min = row(page, "0:2").getByTestId("range-min");
  await min.fill("0.1");
  await min.press("Enter");
  await expect(rangeRows(page).first()).toHaveText("Range 0.10-2.00 (mm)");
  await blurPanel(page);
  await page.keyboard.press("Control+z");
  await expect(rangeRows(page).first()).toHaveText("Range 0.00-2.00 (mm)");
  // The next range is 2.00-2.10: delta < min heights, so + cannot split it.
  await row(page, "0:2").getByTestId("range-add").click();
  await expect(rangeRows(page)).toHaveCount(2);
  await blurPanel(page);
  await page.keyboard.press("Control+y");
  await expect(rangeRows(page).first()).toHaveText("Range 0.10-2.00 (mm)");
});

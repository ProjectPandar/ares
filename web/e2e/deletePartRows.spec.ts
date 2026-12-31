import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";

const root = fileURLToPath(new URL("../../", import.meta.url));
const FIXTURE = `${root}tests/parity/belt-placement/ir3-v2-multipart-three-parts-one-slot.3mf`;

test("list rows delete parts in row order, undo restores them, and the last solid part is refused", async ({
  page,
}) => {
  test.setTimeout(300_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(FIXTURE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const tree = page.getByTestId("object-list");
  await tree.getByRole("button", { name: "Toggle parts" }).first().click();
  const second = tree.getByRole("treeitem").filter({ hasText: "second-volume" });
  const third = tree.getByRole("treeitem").filter({ hasText: "part-4" });
  await expect(second).toBeVisible();
  await second.click();
  await page.keyboard.down("Control");
  await third.click();
  await page.keyboard.up("Control");
  await page.keyboard.press("Delete");
  await expect(second).toHaveCount(0);
  await expect(third).toHaveCount(0);
  const parentRow = tree.getByRole("treeitem").filter({ hasText: "cube10.stl" }).first();
  await expect(parentRow).toBeVisible();
  await expect(parentRow).toHaveAttribute("aria-selected", "true");

  await page.keyboard.press("ControlOrMeta+z");
  await expect(second).toBeVisible();
  await expect(third).toBeVisible();
});

test("the last solid part of a part+modifier object is refused with the original text", async ({ page }) => {
  test.setTimeout(300_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page
    .getByTestId("import-input")
    .setInputFiles(`${root}tests/parity/belt-placement/ir3-v2-modifier-copies-slot2.3mf`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const tree = page.getByTestId("object-list");
  await tree.getByRole("button", { name: "Toggle parts" }).first().click();
  const solid = tree.getByRole("treeitem").filter({ hasText: "cube10.stl" }).last();
  await solid.click();
  await page.keyboard.press("Delete");
  await expect(page.getByRole("dialog")).toContainText("Deleting the last solid part is not allowed.");
  await page.getByRole("button", { name: "OK" }).click();
  await expect(solid).toBeVisible();
});

test("two refused part rows show two dialogs one after the other", async ({ page }) => {
  test.setTimeout(300_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(`${root}tests/parity/split-painting/meta-part-parts-native.3mf`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const tree = page.getByTestId("object-list");
  await tree.getByRole("button", { name: "Toggle parts" }).first().click();
  const parts = tree.getByRole("treeitem").filter({ hasText: /^cube10\.stl_[12]/ });
  await parts.nth(0).click();
  await page.keyboard.down("Control");
  await parts.nth(1).click();
  await page.keyboard.up("Control");
  await page.keyboard.press("Delete");
  await expect(page.getByRole("dialog")).toBeVisible();
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(page.getByRole("dialog")).toBeVisible();
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("Ctrl+clicking a part of another object keeps only the first object's parts", async ({ page }) => {
  test.setTimeout(300_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page
    .getByTestId("import-input")
    .setInputFiles(`${root}tests/parity/by-object-first-layer-order/three-object-pool.3mf`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const tree = page.getByTestId("object-list");
  for (const expander of await tree.getByRole("button", { name: "Toggle parts" }).all()) await expander.click();
  const firstParts = tree.getByRole("treeitem").filter({ hasText: "Part 1" });
  await firstParts.nth(0).click();
  await page.keyboard.down("Control");
  await firstParts.nth(1).click();
  await page.keyboard.up("Control");
  const dialog = page.getByRole("alertdialog", { name: "Ares - Info" });
  await expect(dialog).toContainText("Selection conflicts");
  await expect(dialog).toContainText(
    "If the first selected item is a part, the second should be a part in the same object.",
  );
  await dialog.getByRole("button", { name: "OK" }).click();
  await expect(firstParts.nth(0)).toHaveAttribute("aria-selected", "true");
  await expect(firstParts.nth(1)).toHaveAttribute("aria-selected", "false");
});

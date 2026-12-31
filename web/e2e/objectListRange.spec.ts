import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const FIXTURE = fileURLToPath(new URL("../../tests/parity/object-list-range/list.3mf", import.meta.url));
const tree = (page: Page) => page.getByTestId("object-list");
const row = (page: Page, name: string) =>
  tree(page)
    .locator(".object-row")
    .filter({ has: page.locator(".object-name", { hasText: new RegExp(`^${name}$`) }) });
const selected = async (page: Page) =>
  tree(page).locator('.object-row:not(.plate-row)[aria-selected="true"] .object-name').allTextContents();

async function open(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(FIXTURE);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await row(page, "B").getByRole("button", { name: "Toggle parts" }).click();
  await expect(row(page, "B1")).toBeVisible();
}

async function conflict(page: Page, text: string) {
  const dialog = page.getByRole("alertdialog", { name: "OrcaSlicer - Info" });
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText("Selection conflicts");
  await expect(dialog).toContainText(text);
  await dialog.getByRole("button", { name: "OK" }).click();
  await expect(dialog).toHaveCount(0);
}

test("range clicks follow the source rules and Ares's known-click conflict decisions", async ({ page }) => {
  test.setTimeout(180_000);
  await open(page);
  await row(page, "A").click();
  await row(page, "C").click({ modifiers: ["Shift"] });
  expect(await selected(page)).toEqual(["A", "B", "C"]);

  await open(page);
  await row(page, "B1").click();
  await row(page, "B2").click({ modifiers: ["Shift"] });
  expect(await selected(page)).toEqual(["B1", "B2"]);

  await open(page);
  await row(page, "B1").click();
  await row(page, "C").click({ modifiers: ["Shift"] });
  expect(await selected(page)).toEqual(["B1", "B2"]);

  await open(page);
  await row(page, "B").click();
  await row(page, "B2").click({ modifiers: ["Shift"] });
  expect(await selected(page)).toEqual(["B"]);
  await conflict(page, "If the first selected item is an object, the second should also be an object.");

  await open(page);
  await row(page, "B").click();
  await row(page, "B1").click({ modifiers: ["Control"] });
  expect(await selected(page)).toEqual(["B"]);
  await conflict(page, "If the first selected item is an object, the second should also be an object.");

  await open(page);
  await row(page, "A").click();
  await row(page, "B1").click({ modifiers: ["Control"] });
  expect(await selected(page)).toEqual(["A"]);
  await conflict(page, "If the first selected item is an object, the second should also be an object.");

  await open(page);
  await row(page, "B1").click();
  await row(page, "A").click({ modifiers: ["Control"] });
  expect(await selected(page)).toEqual(["B1"]);

  await open(page);
  await row(page, "A").click();
  await row(page, "D").click({ modifiers: ["Shift"] });
  expect(await selected(page)).toEqual(["A", "B", "C", "D"]);
});

test("Delete after two selected objects removes only those objects", async ({ page }) => {
  test.setTimeout(120_000);
  await open(page);
  await row(page, "A").click();
  await row(page, "C").click({ modifiers: ["Shift"] });
  await page.keyboard.press("Delete");
  await expect(row(page, "A")).toHaveCount(0);
  await expect(row(page, "B")).toHaveCount(0);
  await expect(row(page, "C")).toHaveCount(0);
  await expect(row(page, "D")).toBeVisible();
});

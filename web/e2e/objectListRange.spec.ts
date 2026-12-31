import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { clickCanvas, project, volumeWorldPoint } from "./cameraProjection";
import { uiProbe } from "./platerOpsOracle";

const FIXTURE = fileURLToPath(new URL("../../tests/parity/object-list-range/list.3mf", import.meta.url));
const MODIFIER = fileURLToPath(new URL("../../tests/parity/object-layer-ranges/modifier-range.3mf", import.meta.url));
const tree = (page: Page) => page.getByTestId("object-list");
const row = (page: Page, name: string) =>
  tree(page)
    .locator(".object-row")
    .filter({ has: page.locator(".object-name", { hasText: new RegExp(`^${name}$`) }) });
const selected = async (page: Page) =>
  tree(page).locator('.object-row:not(.plate-row)[aria-selected="true"] .object-name').allTextContents();

async function open(page: Page, fixture = FIXTURE, object = "B") {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await row(page, object).getByRole("button", { name: "Toggle parts" }).click();
  await expect(tree(page).locator(".object-part").first()).toBeVisible();
}

async function conflict(page: Page, text: string) {
  const dialog = page.getByRole("alertdialog", { name: "Ares - Info" });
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

  await row(page, "B1").click();
  await row(page, "B2").click({ modifiers: ["Shift"] });
  expect(await selected(page)).toEqual(["B1", "B2"]);

  await row(page, "B1").click();
  await row(page, "C").click({ modifiers: ["Shift"] });
  expect(await selected(page)).toEqual(["B1", "B2"]);

  await row(page, "B").click();
  await row(page, "B2").click({ modifiers: ["Shift"] });
  expect(await selected(page)).toEqual(["B"]);
  await conflict(page, "If the first selected item is an object, the second should also be an object.");

  await row(page, "B").click();
  await row(page, "B1").click({ modifiers: ["Control"] });
  expect(await selected(page)).toEqual(["B"]);
  await conflict(page, "If the first selected item is an object, the second should also be an object.");

  await row(page, "A").click();
  await row(page, "B1").click({ modifiers: ["Control"] });
  expect(await selected(page)).toEqual(["A"]);
  await conflict(page, "If the first selected item is an object, the second should also be an object.");

  await row(page, "B1").click();
  await row(page, "A").click({ modifiers: ["Control"] });
  expect(await selected(page)).toEqual(["B1"]);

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

test("a Ctrl click after select all keeps the other objects", async ({ page }) => {
  page.setDefaultTimeout(20_000);
  await open(page);
  await row(page, "A").click();
  await page.keyboard.press("Control+Shift+a");
  await row(page, "C").click({ modifiers: ["Control"] });
  expect(await selected(page)).toEqual(["A", "B", "D"]);
});

test("a range upwards from a part keeps the parts of its own object", async ({ page }) => {
  page.setDefaultTimeout(20_000);
  await open(page);
  await row(page, "C").click({ button: "right" });
  await page
    .getByRole("menu", { name: "Object menu" })
    .getByRole("menuitem", { name: "Add Part", exact: true })
    .click();
  await page
    .getByRole("menu", { name: "Add Part", exact: true })
    .getByRole("menuitem", { name: "Cube", exact: true })
    .click();
  const dialog = page.getByRole("dialog", { name: "Cube", exact: true });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await row(page, "C").getByRole("button", { name: "Toggle parts" }).click();
  await row(page, "Generic-Cube").click();
  await row(page, "B1").click({ modifiers: ["Shift"] });
  expect(await selected(page)).toEqual(["C1", "Generic-Cube"]);
  await conflict(page, "If the first selected item is a part, the second should be a part in the same object.");
});

test("a part clicked with Ctrl beside a selected height range is a conflict", async ({ page }) => {
  page.setDefaultTimeout(20_000);
  await open(page, MODIFIER, "cube10.stl");
  const range = page.getByTestId("layer-range-row");
  await expect(range).toBeVisible();
  await range.click();
  await expect(page.getByTestId("object-layers-panel")).toBeVisible();
  await page
    .getByTestId("object-list")
    .locator(".object-row.object-part")
    .filter({ hasText: "epsilon-modifier" })
    .click({ modifiers: ["Control"] });
  await conflict(page, "If the first selected item is a part, the second should be a part in the same object.");
  await expect(range).toHaveAttribute("aria-selected", "true");
});

test("Ctrl+A in the list selects siblings, then all objects, then the current plate after a canvas click", async ({
  page,
}) => {
  test.setTimeout(60_000);
  await open(page);
  await row(page, "B1").click();
  await page.keyboard.press("Control+a");
  expect(await selected(page)).toEqual(["B1", "B2"]);
  await page.keyboard.press("Control+a");
  expect(await selected(page)).toEqual(["A", "B", "C", "D"]);
  const probe = await uiProbe(page);
  const index = probe.objects.findIndex(({ id }) => id === 6);
  const point = volumeWorldPoint(probe.objects[index].instances[0].matrix, probe.objects[index].volumes[0].matrix);
  await clickCanvas(page, await project(page, point), "left");
  await page.keyboard.press("Control+a");
  expect(await selected(page)).toEqual(["A", "B", "C"]);
});

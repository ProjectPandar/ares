// Part clipboard and part deletion (`Selection.cpp:2113-2186`, `:3224-3291`,
// `:1893-1996`; docs/architecture/2026-12-25-plater-paste-parts.md).
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import type { PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import {
  callOracle,
  importAppFixture,
  loadOracle,
  openApp,
  openOracle,
  oracleScene,
  startOracleServer,
  uiProbe,
} from "./platerOpsOracle";

const fixture = (name: string) =>
  new Uint8Array(readFileSync(fileURLToPath(new URL(`../../tests/parity/planar-cut/${name}`, import.meta.url))));
const rows = (page: Page) => page.getByTestId("object-list").getByRole("treeitem");
const parts = (page: Page) => page.getByTestId("object-list").locator(".object-row.object-part");
const ctrl = "ControlOrMeta";

let server: PreviewServer;
let oracleUrl: string;

test.beforeAll(async () => {
  const outDir = test.info().project.outputDir;
  ({ server, url: oracleUrl } = await startOracleServer(`${outDir}/plate-paste-parts-oracle`));
});

test.afterAll(async () => server?.close());

async function loadParts(page: Page, name = "split-nonmodel-modifier.3mf") {
  await openApp(page);
  await importAppFixture(page, name, fixture(name));
  await rows(page).nth(1).getByRole("button", { name: "Toggle parts" }).click();
  await expect(parts(page)).toHaveCount(2);
}

async function selectBothParts(page: Page) {
  await parts(page).nth(0).click();
  await parts(page)
    .nth(1)
    .click({ modifiers: ["Control"] });
}

const objectParts = async (page: Page) =>
  (await uiProbe(page)).objects.map(({ volumes }) => volumes.map(({ type }) => type));

async function dismissError(page: Page) {
  const dialog = page.getByRole("alertdialog");
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText("Deleting the last solid part is not allowed.");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toBeHidden();
}

test("Pasted part on a rotated, scaled and mirrored instance uses the hand-computed offset", async ({ page }) => {
  test.setTimeout(180_000);
  const bytes = fixture("clipboard-parts-two.3mf");
  await openOracle(page, oracleUrl);
  // The first object gets a modifier, since a copy of an object's only part is a copy of the object.
  await loadOracle(page, "split-nonmodel-modifier.3mf", fixture("split-nonmodel-modifier.3mf"));
  await callOracle(page, "copyParts", [[0, 0, 1]]);
  await loadOracle(page, "clipboard-parts-two.3mf", bytes);
  await callOracle(page, "pasteParts", 0, 0);
  await callOracle(page, "copyParts", [[0, 0, 0]]);
  await callOracle(page, "pasteParts", 1, 0);
  const scene = await oracleScene(page);
  const destination = scene.objects[1];
  expect(destination.volumes).toHaveLength(2);
  const pasted = destination.volumes[1];
  expect(pasted.type).toBe("ModelPart");
  // Column-major volume transform translation: hand-computed (3.5, -19/3, 0).
  expect(pasted.matrix[12]).toBeCloseTo(3.5, 9);
  expect(pasted.matrix[13]).toBeCloseTo(-19 / 3, 9);
  expect(pasted.matrix[14]).toBeCloseTo(0, 9);
  // World translation after destination instance: hand-computed (205, 63, 2).
  const instance = destination.instances[0].matrix;
  expect(
    instance[12] + instance[0] * pasted.matrix[12] + instance[4] * pasted.matrix[13] + instance[8] * pasted.matrix[14],
  ).toBeCloseTo(205, 9);
  expect(
    instance[13] + instance[1] * pasted.matrix[12] + instance[5] * pasted.matrix[13] + instance[9] * pasted.matrix[14],
  ).toBeCloseTo(63, 9);
  expect(
    instance[14] + instance[2] * pasted.matrix[12] + instance[6] * pasted.matrix[13] + instance[10] * pasted.matrix[14],
  ).toBeCloseTo(2, 9);
});

test("Ctrl+C and Ctrl+V on a part row paste through the clipboard queue and undo", async ({ page }) => {
  test.setTimeout(180_000);
  await loadParts(page);
  const before = await uiProbe(page);
  const source = before.objects[0].volumes[1];
  await parts(page).nth(1).click();
  await expect(parts(page).nth(1)).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press(`${ctrl}+c`);
  await page.keyboard.press(`${ctrl}+v`);
  await expect.poll(async () => (await uiProbe(page)).objects[0].volumes.length).toBe(3);
  const after = await uiProbe(page);
  const pasted = after.objects[0].volumes[2];
  expect(pasted.type).toBe("ParameterModifier");
  expect(pasted.name).toBe(source.name);
  expect(pasted.id).not.toBe(source.id);
  expect(pasted.matrix).toEqual(source.matrix);
  await page.keyboard.press(`${ctrl}+z`);
  await expect.poll(async () => (await uiProbe(page)).objects[0].volumes.length).toBe(2);
  await page.keyboard.press(`${ctrl}+y`);
  await expect.poll(async () => (await uiProbe(page)).objects[0].volumes.length).toBe(3);
  expect((await uiProbe(page)).objects[0].volumes[2].id).toBe(pasted.id);
});

test("Delete on a part row removes only that part", async ({ page }) => {
  test.setTimeout(180_000);
  await loadParts(page);
  await parts(page).nth(1).click();
  await page.keyboard.press("Delete");
  await expect.poll(async () => (await uiProbe(page)).objects[0].volumes.length).toBe(1);
  expect((await uiProbe(page)).objects[0].volumes[0].type).toBe("ModelPart");
  await page.keyboard.press(`${ctrl}+z`);
  await expect.poll(async () => (await uiProbe(page)).objects[0].volumes.length).toBe(2);
});

test("Part context menu Delete removes the modifier and undo restores it", async ({ page }) => {
  test.setTimeout(180_000);
  await loadParts(page);
  await parts(page).nth(1).click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu).toBeVisible();
  await menu.getByRole("menuitem", { name: "Delete", exact: true }).click();
  await expect.poll(async () => (await uiProbe(page)).objects[0].volumes.length).toBe(1);
  await page.keyboard.press(`${ctrl}+z`);
  await expect.poll(async () => (await uiProbe(page)).objects[0].volumes.length).toBe(2);
});

test("Cutting a modifier and pasting it into the remaining part restores a modifier", async ({ page }) => {
  test.setTimeout(180_000);
  await loadParts(page);
  await parts(page).nth(1).click();
  await page.keyboard.press(`${ctrl}+x`);
  await expect.poll(async () => (await uiProbe(page)).objects[0].volumes.length).toBe(1);
  await rows(page).nth(1).click();
  await page.keyboard.press(`${ctrl}+v`);
  await expect.poll(async () => (await uiProbe(page)).objects[0].volumes.length).toBe(2);
  expect((await uiProbe(page)).objects[0].volumes.map(({ type }) => type)).toEqual(["ModelPart", "ParameterModifier"]);
});

test("Cutting all parts cuts the object, and a paste brings it back", async ({ page }) => {
  test.setTimeout(180_000);
  await loadParts(page);
  await selectBothParts(page);
  await page.keyboard.press(`${ctrl}+x`);
  await expect(rows(page).filter({ hasText: "cut-prism" })).toHaveCount(0);
  await page.keyboard.press(`${ctrl}+v`);
  await expect.poll(() => objectParts(page)).toEqual([["ModelPart", "ParameterModifier"]]);
});

test("With all parts selected the Delete key keeps the last solid and Delete Selected removes the object", async ({
  page,
}) => {
  test.setTimeout(180_000);
  await loadParts(page);
  await selectBothParts(page);
  await page.keyboard.press("Delete");
  await dismissError(page);
  await expect.poll(() => objectParts(page)).toEqual([["ModelPart"]]);
  await expect(rows(page).nth(1)).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press(`${ctrl}+z`);
  await expect.poll(() => objectParts(page)).toEqual([["ModelPart", "ParameterModifier"]]);

  await selectBothParts(page);
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("menuitem", { name: "Delete Selected" }).click();
  await expect(rows(page).filter({ hasText: "cut-prism" })).toHaveCount(0);
});

test("Cutting the last solid part alone refuses and keeps the model", async ({ page }) => {
  test.setTimeout(180_000);
  await loadParts(page);
  await parts(page).nth(0).click();
  await page.keyboard.press(`${ctrl}+x`);
  await dismissError(page);
  expect((await uiProbe(page)).objects[0].volumes.map(({ type }) => type)).toEqual(["ModelPart", "ParameterModifier"]);
  await parts(page).nth(0).click();
  await page.keyboard.press(`${ctrl}+v`);
  await expect.poll(async () => (await uiProbe(page)).objects[0].volumes.length).toBe(3);
});

// The two answers for a part of a cut object (`GUI_ObjectList.cpp:2969-2996`, `:3680-3754`;
// docs/architecture/2026-12-25-plater-cut-info.md).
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
  startOracleServer,
  uiProbe,
} from "./platerOpsOracle";

const fixture = (name: string) =>
  new Uint8Array(readFileSync(fileURLToPath(new URL(`../../tests/parity/planar-cut/${name}`, import.meta.url))));
const rows = (page: Page) => page.getByTestId("object-list").getByRole("treeitem");
const parts = (page: Page) => page.getByTestId("object-list").locator(".object-row.object-part");
const connectors = (page: Page) => rows(page).filter({ hasText: "Cut connectors" });
const dialog = (page: Page) => page.getByRole("alertdialog");
const answer = (page: Page, name: string) => dialog(page).getByRole("button", { name, exact: true });

/** The rows after the plate's: the whole prism, the half with the hole and the half with the peg. */
const [WHOLE, UPPER, LOWER] = [1, 2, 3];
const CUT = {
  types: [["ModelPart"], ["ModelPart", "NegativeVolume"], ["ModelPart", "ModelPart", "NegativeVolume"]],
  isCut: [false, true, true],
};

let server: PreviewServer;
let oracleUrl: string;

test.beforeAll(async () => {
  const outDir = test.info().project.outputDir;
  ({ server, url: oracleUrl } = await startOracleServer(`${outDir}/plate-cut-info-oracle`));
});

test.afterAll(async () => server?.close());

const model = async (page: Page) => {
  const { objects } = await uiProbe(page);
  return {
    types: objects.map(({ volumes }) => volumes.map(({ type }) => type)),
    isCut: objects.map(({ isCut }) => isCut),
  };
};

/** Opens a project with one prism cut by a peg, and a negative volume pasted into its lower half. */
async function openCutProject(page: Page) {
  await openOracle(page, oracleUrl);
  await loadOracle(page, "clone-multivolume.3mf", fixture("clone-multivolume.3mf"));
  await callOracle(page, "copyParts", [[0, 0, 1]]);
  await loadOracle(page, "align-front-two-objects.3mf", fixture("align-front-two-objects.3mf"));
  const plug = {
    style: "prism",
    shape: "square",
    center: [80, 50],
    radius: 1.5,
    depth: 2,
    radiusTolerance: 0.1,
    heightTolerance: 0.1,
  };
  await callOracle(page, "cut", 0, 0, 5, { plug });
  await callOracle(page, "pasteParts", 2, 0);
  const saved = await callOracle<number[]>(page, "saveProject");
  await openApp(page);
  await importAppFixture(page, "cut.3mf", Uint8Array.from(saved));
  expect(await model(page)).toEqual(CUT);
}

const expand = (page: Page, row: number) => rows(page).nth(row).getByRole("button", { name: "Toggle parts" }).click();

test("The connectors of a cut are one row, and deleting it offers to delete them all", async ({ page }) => {
  test.setTimeout(180_000);
  await openCutProject(page);
  await expand(page, LOWER);
  await expect(parts(page)).toHaveCount(3);
  await expand(page, UPPER);
  await expect(parts(page)).toHaveCount(4);
  await expect(connectors(page)).toHaveCount(2);

  await connectors(page).first().click();
  await page.keyboard.press("Delete");
  await expect(dialog(page)).toContainText("Delete connector from object which is a part of cut");
  await expect(dialog(page)).toContainText("This action will break a cut correspondence.");
  await expect(dialog(page)).toContainText("you can delete all connectors from all related objects.");
  await expect(answer(page, "Cancel")).toBeFocused();
  await answer(page, "Cancel").click();
  await expect(dialog(page)).toBeHidden();
  expect(await model(page)).toEqual(CUT);

  await connectors(page).last().getByRole("button", { name: "Delete cut connectors" }).click();
  await answer(page, "Delete all connectors").click();
  await expect
    .poll(() => model(page))
    .toEqual({ types: [["ModelPart"], ["ModelPart"], ["ModelPart", "NegativeVolume"]], isCut: CUT.isCut });
  await expect(connectors(page)).toHaveCount(0);

  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(() => model(page)).toEqual(CUT);
  await expect(connectors(page)).toHaveCount(2);
});

test("A part of a cut can be deleted once the cut info is invalidated", async ({ page }) => {
  test.setTimeout(180_000);
  await openCutProject(page);
  await expand(page, LOWER);
  // The connectors' row comes first.
  await parts(page).nth(1).click();
  await page.keyboard.press("Delete");
  await expect(dialog(page)).toContainText("Delete solid part from object which is a part of cut");
  await answer(page, "Cancel").click();

  await parts(page).nth(2).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Delete", exact: true }).click();
  await expect(dialog(page)).toContainText("Delete negative volume from object which is a part of cut");
  await expect(answer(page, "Delete all connectors")).toHaveCount(0);
  await answer(page, "Invalidate cut info").click();
  const free = { types: CUT.types, isCut: [false, false, false] };
  await expect.poll(() => model(page)).toEqual(free);
  await expect(connectors(page)).toHaveCount(0);
  await expect(parts(page)).toHaveCount(3);

  await parts(page).nth(2).click();
  await page.keyboard.press("Delete");
  await expect
    .poll(async () => (await model(page)).types)
    .toEqual([["ModelPart"], ["ModelPart", "NegativeVolume"], ["ModelPart", "ModelPart"]]);

  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(() => model(page)).toEqual(free);
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(() => model(page)).toEqual(CUT);
});

test("The object menu invalidates the cut info of a cut object only", async ({ page }) => {
  test.setTimeout(180_000);
  await openCutProject(page);
  const item = page.getByRole("menuitem", { name: "Invalidate cut info", exact: true });
  await rows(page).nth(WHOLE).click({ button: "right" });
  await expect(page.getByRole("menuitem", { name: "Clone", exact: true })).toBeVisible();
  await expect(item).toHaveCount(0);
  await page.keyboard.press("Escape");

  await rows(page).nth(UPPER).click({ button: "right" });
  await item.click();
  await expect.poll(() => model(page)).toEqual({ types: CUT.types, isCut: [false, false, false] });
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(() => model(page)).toEqual(CUT);
});

const HALF = { types: [["ModelPart"], ["ModelPart", "ModelPart", "NegativeVolume"]], isCut: [false, false] };
const DELETE_WARNING = [
  "Delete object which is a part of cut object",
  "You are trying to delete an object which is a part of a cut object.",
  "This action will break a cut correspondence.",
  "After that, model consistency can't be guaranteed.",
];

test("Deleting an object of a cut asks first and frees the other half", async ({ page }) => {
  test.setTimeout(180_000);
  await openCutProject(page);
  const menuDelete = async (row: number) => {
    await rows(page).nth(row).click({ button: "right" });
    await page.getByRole("menuitem", { name: "Delete", exact: true }).click();
  };
  await menuDelete(UPPER);
  for (const text of DELETE_WARNING) await expect(dialog(page)).toContainText(text);
  await expect(answer(page, "Cancel")).toBeFocused();
  await answer(page, "Cancel").click();
  await expect(dialog(page)).toBeHidden();
  expect(await model(page)).toEqual(CUT);

  await menuDelete(UPPER);
  await answer(page, "Delete").click();
  await expect.poll(() => model(page)).toEqual(HALF);
  await expect(connectors(page)).toHaveCount(0);

  // Undo restores the deleted half and cut correspondence; redo deletes it again.
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(() => model(page)).toEqual(CUT);
  await page.keyboard.press("ControlOrMeta+y");
  await expect.poll(() => model(page)).toEqual(HALF);
  await expect(connectors(page)).toHaveCount(0);
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(() => model(page)).toEqual(CUT);

  // Deleting only a part of the cut object still opens the part dialog and keeps the cut.
  await expand(page, LOWER);
  await expect(connectors(page)).toHaveCount(1);
  await parts(page).nth(1).click();
  await page.keyboard.press("Delete");
  await expect(dialog(page)).toContainText("Delete solid part from object which is a part of cut");
  await answer(page, "Cancel").click();
  await expect(dialog(page)).toBeHidden();
  expect(await model(page)).toEqual(CUT);

  await rows(page).nth(UPPER).click();
  await page.keyboard.press("Delete");
  await expect(dialog(page)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toBeHidden();
  expect(await model(page)).toEqual(CUT);
  await page.keyboard.press("Delete");
  await expect(dialog(page)).toBeVisible();
  await answer(page, "Delete").click();
  await expect.poll(() => model(page)).toEqual(HALF);

  // The half that stays is no longer a cut object: its peg is a plain part, and deleting a part or the object asks nothing.
  await expect(connectors(page)).toHaveCount(0);
  await expect(parts(page)).toHaveCount(3);
  await parts(page).nth(2).click();
  await page.keyboard.press("Delete");
  await expect
    .poll(() => model(page))
    .toEqual({ types: [["ModelPart"], ["ModelPart", "ModelPart"]], isCut: [false, false] });
  await menuDelete(UPPER);
  await expect.poll(() => model(page)).toEqual({ types: [["ModelPart"]], isCut: [false] });
});

test("Cutting an object of a cut to the clipboard copies it even when it stays", async ({ page }) => {
  test.setTimeout(180_000);
  await openCutProject(page);
  await rows(page).nth(UPPER).click();
  await page.keyboard.press("ControlOrMeta+x");
  await answer(page, "Cancel").click();
  await expect(dialog(page)).toBeHidden();
  expect(await model(page)).toEqual(CUT);
  await page.keyboard.press("ControlOrMeta+v");
  await expect
    .poll(() => model(page))
    .toEqual({ types: [...CUT.types, ["ModelPart", "NegativeVolume"]], isCut: [...CUT.isCut, false] });
});

test("Delete All of a plate asks once for the cut objects on it", async ({ page }) => {
  test.setTimeout(180_000);
  await openCutProject(page);
  const deleteAll = async () => {
    await rows(page).first().click({ button: "right" });
    await page.getByRole("menuitem", { name: "Delete All", exact: true }).click();
  };
  await deleteAll();
  await answer(page, "Cancel").click();
  await expect(dialog(page)).toBeHidden();
  expect(await model(page)).toEqual(CUT);
  await deleteAll();
  await answer(page, "Delete").click();
  await expect.poll(() => model(page)).toEqual({ types: [], isCut: [] });
});

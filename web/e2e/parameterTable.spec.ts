// Object/Part Parameter Table: entries, refusal, edit/undo/reset, copy/paste warnings and saved metadata.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";

const root = fileURLToPath(new URL("../../", import.meta.url));
const x1c = `${root}tests/parity/adaptive-cubic-bodies/x1c-adaptive.3mf`;
const seam = `${root}tests/parity/coints-comma-regression/seam-variant.3mf`;
const h2c = `${root}tests/parity/h2c-startup-hotend.3mf`;

const status = (page: Page) => page.getByTestId("status");
const tree = (page: Page) => page.getByTestId("object-list");
const dialog = (page: Page) => page.getByRole("dialog", { name: "Object/Part Settings" });

async function open(page: Page, path: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function openFromMenu(page: Page, name: string) {
  await tree(page).getByRole("treeitem").filter({ hasText: name }).first().click({ button: "right" });
  await page
    .getByRole("menu", { name: "Object menu" })
    .getByRole("menuitem", { name: "Edit in Parameter Table" })
    .click();
  await expect(dialog(page)).toBeVisible();
}

async function closeDialog(page: Page) {
  await dialog(page).getByRole("button", { name: "Close", exact: true }).click();
  await expect(dialog(page)).toHaveCount(0);
}

async function saveProject(page: Page, info: TestInfo, name: string) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  const pending = page.waitForEvent("download");
  await page.getByRole("menuitem", { name: "Save Project", exact: true }).click();
  const path = info.outputPath(`${name}.3mf`);
  await (await pending).saveAs(path);
  return path;
}

function xmlOf(file: string, member: string) {
  return strFromU8(unzipSync(readFileSync(file))[member]);
}

function objectMetadata(xml: string) {
  return Object.fromEntries(
    [...xml.matchAll(/<object id="\d+"[^>]*>([\s\S]*?)<\/object>/g)].map((match) => {
      const body = match[1];
      const name = /<metadata key="name" value="([^"]*)"\s*\/>/.exec(body)?.[1] ?? "";
      const objectBody = body.replace(/<part\b[^>]*>[\s\S]*?<\/part>/g, "");
      const keys = Object.fromEntries(
        [...objectBody.matchAll(/<metadata key="([^"]+)" value="([^"]*)"\s*\/>/g)].map((item) => [item[1], item[2]]),
      );
      return [name, keys];
    }),
  );
}

function partMetadata(xml: string, name: string) {
  const part = [...xml.matchAll(/<part\b[^>]*>([\s\S]*?)<\/part>/g)]
    .map((match) => match[1])
    .find((body) => body.includes(`value="${name}"`));
  if (!part) return undefined;
  return Object.fromEntries(
    [...part.matchAll(/<metadata key="([^"]+)" value="([^"]*)"\s*\/>/g)].map((item) => [item[1], item[2]]),
  );
}

const cell = (page: Page, column: string, volumeId?: number) =>
  volumeId === undefined
    ? dialog(page).locator(`td[data-column="${column}"]:not([data-volume-id])`)
    : dialog(page).locator(`td[data-column="${column}"][data-volume-id="${volumeId}"]`);

test("opening and closing the table leaves the saved project unchanged", async ({ page }, info) => {
  test.setTimeout(120_000);
  await open(page, x1c);
  const before = await saveProject(page, info, "before");
  await openFromMenu(page, "compound.stl");
  await expect(cell(page, "wall_loops").locator("input")).toHaveValue("2");
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
  const after = await saveProject(page, info, "after");
  expect(xmlOf(after, "Metadata/model_settings.config")).toBe(xmlOf(before, "Metadata/model_settings.config"));
});

test("object rule edits take one undo step and reset restores inheritance", async ({ page }, info) => {
  test.setTimeout(180_000);
  await open(page, x1c);
  await openFromMenu(page, "compound.stl");
  const layer = cell(page, "layer_height").locator("input");
  await expect(layer).toHaveValue("0.20");
  await layer.fill("0.01");
  await layer.press("Enter");
  const ruleDialog = page.getByTestId("config-rules-dialog");
  await expect(ruleDialog).toContainText("0.08 mm");
  await ruleDialog.getByRole("button", { name: "Adjust", exact: true }).click();
  await expect(ruleDialog).toHaveCount(0);
  await expect(layer).toHaveValue("0.08");
  await closeDialog(page);
  let xml = xmlOf(await saveProject(page, info, "rule"), "Metadata/model_settings.config");
  expect(objectMetadata(xml)["compound.stl"]).toMatchObject({ layer_height: "0.08" });

  await page.keyboard.press("ControlOrMeta+z");
  await openFromMenu(page, "compound.stl");
  await expect(cell(page, "layer_height").locator("input")).toHaveValue("0.20");
  const walls = cell(page, "wall_loops").locator("input");
  await walls.fill("5");
  await walls.press("Enter");
  await expect(walls).toHaveValue("5");
  await closeDialog(page);
  xml = xmlOf(await saveProject(page, info, "walls"), "Metadata/model_settings.config");
  expect(objectMetadata(xml)["compound.stl"]).toMatchObject({ wall_loops: "5" });

  await openFromMenu(page, "compound.stl");
  await dialog(page).getByRole("button", { name: "Reset wall_loops compound.stl", exact: true }).click();
  await expect(cell(page, "wall_loops").locator("input")).toHaveValue("2");
  await closeDialog(page);
  xml = xmlOf(await saveProject(page, info, "reset"), "Metadata/model_settings.config");
  expect(objectMetadata(xml)["compound.stl"]).not.toHaveProperty("wall_loops");
});

test("part edits, copy/paste warnings and internal clipboard precedence", async ({ page }, info) => {
  test.setTimeout(180_000);
  await open(page, seam);
  await page.getByRole("button", { name: "View all object's settings", exact: true }).click();
  await expect(dialog(page)).toBeVisible();
  const part = cell(page, "wall_loops", 1).locator("input");
  await expect(part).toHaveValue("2");
  await part.fill("5");
  await part.press("Enter");
  await expect(part).toHaveValue("5");
  await closeDialog(page);
  let xml = xmlOf(await saveProject(page, info, "part"), "Metadata/model_settings.config");
  expect(partMetadata(xml, "cube10.stl")).toMatchObject({ wall_loops: "5" });
  expect(partMetadata(xml, "epsilon-modifier")).toMatchObject({ wall_loops: "2" });

  await openFromMenu(page, "cube10.stl");
  const objectWalls = cell(page, "wall_loops");
  await objectWalls.locator("input").fill("4");
  await objectWalls.locator("input").press("Enter");
  await expect(objectWalls.locator("input")).toHaveValue("4");
  await objectWalls.click();
  await page.keyboard.press("ControlOrMeta+c");
  await page.evaluate(() => navigator.clipboard?.writeText("7").catch(() => undefined));
  const part2 = cell(page, "wall_loops", 2);
  await part2.click();
  await page.keyboard.press("ControlOrMeta+v");
  await expect(part2.locator("input")).toHaveValue("4");
  await expect(dialog(page).getByRole("alert")).toHaveCount(0);
  await closeDialog(page);
  await page.keyboard.press("ControlOrMeta+z");
  await openFromMenu(page, "cube10.stl");
  await expect(cell(page, "wall_loops", 2).locator("input")).toHaveValue("2");
  await closeDialog(page);
  await page.keyboard.press("ControlOrMeta+Shift+z");
  await openFromMenu(page, "cube10.stl");
  await expect(cell(page, "wall_loops", 2).locator("input")).toHaveValue("4");

  // A block copied as more than one cell warns on paste.
  await objectWalls.click({ position: { x: 2, y: 2 } });
  await cell(page, "sparse_infill_density").click({ modifiers: ["Shift"], position: { x: 2, y: 2 } });
  await expect(dialog(page).locator("td.selected")).toHaveCount(3);
  await page.keyboard.press("ControlOrMeta+c");
  await objectWalls.click({ position: { x: 2, y: 2 } });
  await page.keyboard.press("ControlOrMeta+v");
  await expect(dialog(page).getByRole("alert")).toContainText("Copying multiple cells is not supported.");
  await dialog(page).getByRole("alert").getByRole("button", { name: "OK", exact: true }).click();

  // A single copied cell only pastes into the same column.
  await objectWalls.click({ position: { x: 2, y: 2 } });
  await page.keyboard.press("ControlOrMeta+c");
  await cell(page, "layer_height").click({ position: { x: 2, y: 2 } });
  await page.keyboard.press("ControlOrMeta+v");
  await expect(dialog(page).getByRole("alert")).toContainText(
    "One cell can only be copied to one or more cells in the same column.",
  );
  await closeDialog(page);
  xml = xmlOf(await saveProject(page, info, "paste"), "Metadata/model_settings.config");
  expect(partMetadata(xml, "epsilon-modifier")).not.toHaveProperty("wall_loops");
  expect(objectMetadata(xml)["cube10.stl"]).toMatchObject({ wall_loops: "4" });
});

test("the table refuses printers with several extruders", async ({ page }) => {
  test.setTimeout(120_000);
  await open(page, h2c);
  await page.getByRole("button", { name: "View all object's settings", exact: true }).click();
  const refusal = page.getByRole("dialog", { name: "Not available" });
  await expect(refusal).toContainText(
    "Currently, the object configuration form cannot be used with a multiple-extruder printer.",
  );
  await page.keyboard.press("Escape");
  await expect(refusal).toHaveCount(0);
});

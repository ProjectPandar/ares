// Plate Settings window rows "Bed type" and "Print sequence": PlateSettingsDialog.cpp:412-452,
// sync_bed_type :578-588, OK Plater.cpp:23296-23334, PartPlate.cpp:286-358, notice :21618-21634.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { expect, type Locator, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { choosePrinterOption } from "./printerOptions";
import { expectFits } from "./touch";

const root = fileURLToPath(new URL("../../", import.meta.url));
const ARTIFACTS = fileURLToPath(new URL("../../target/web-e2e/plate-print-settings/", import.meta.url));
const LIST = `${root}tests/parity/object-list-range/list.3mf`;
const NOTICE = "Print By Object:\nWe suggest using auto-arrange to avoid collisions when printing.";

const status = (page: Page) => page.getByTestId("status");
const plateRow = (page: Page, id: number) => page.getByRole("treeitem", { name: new RegExp(`^Plate ${id}\\b`) });
const selectPlateRow = (page: Page, id: number) => plateRow(page, id).locator(".object-name").click();
const settingsIcon = (page: Page, id: number) =>
  page.getByRole("button", { name: `Customize plate ${id}`, exact: true });
const dialog = (page: Page) => page.getByRole("dialog", { name: "Plate Settings" });
const action = (page: Page, name: string) => page.getByRole("navigation").getByRole("button", { name, exact: true });
const thumb = (page: Page, id: number) =>
  page.getByRole("navigation", { name: "Plates" }).getByRole("button", { name: `Plate ${id}`, exact: true });
const bed = (page: Page) => dialog(page).getByRole("combobox", { name: "Bed type" });
const sequence = (page: Page) => dialog(page).getByRole("combobox", { name: "Print sequence" });
const ok = (page: Page) => dialog(page).getByRole("button", { name: "OK", exact: true }).click();

function multiBedFixture(): string {
  mkdirSync(ARTIFACTS, { recursive: true });
  const entries = unzipSync(readFileSync(LIST));
  const config = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  config.support_multi_bed_types = "1";
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(config));
  const path = `${ARTIFACTS}multi-bed.3mf`;
  writeFileSync(path, zipSync(entries));
  return path;
}

async function open(page: Page, fixture: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(fixture);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function openSettings(page: Page, id: number) {
  await settingsIcon(page, id).click();
  await expect(dialog(page)).toBeVisible();
  await expect(plateRow(page, id)).toHaveAttribute("aria-selected", "true");
}

async function sliceAll(page: Page) {
  await action(page, "Slicing options").click();
  await page.getByRole("menuitemradio", { name: "Slice all" }).click();
  await action(page, "Slice all").click();
  await expect(page.getByTestId("slice-plate")).toHaveText("2", { timeout: 300_000 });
  await expect(status(page)).toContainText("Slice complete", { timeout: 300_000 });
}

async function unsliced(page: Page): Promise<number[]> {
  await page.getByRole("link", { name: "Preview" }).click();
  const marked: number[] = [];
  for (const id of [1, 2]) if ((await thumb(page, id).textContent())?.includes("Not sliced")) marked.push(id);
  await page.getByRole("link", { name: "Prepare" }).click();
  return marked;
}

async function orangePixels(button: Locator): Promise<number> {
  const { data, info } = await sharp(await button.screenshot())
    .raw()
    .toBuffer({ resolveWithObject: true });
  let count = 0;
  for (let index = 0; index < data.length; index += info.channels) {
    const [r, g, b] = [data[index], data[index + 1], data[index + 2]];
    if (r > 200 && g >= 80 && g <= 170 && b < 90) count += 1;
  }
  return count;
}

test("both rows, grey bed type without support, and 390 px fit", async ({ page }) => {
  test.setTimeout(180_000);
  await open(page, LIST);
  await openSettings(page, 1);
  await expect(bed(page)).toBeDisabled();
  await expect(sequence(page)).toBeEnabled();
  await expect(bed(page)).toHaveValue("");
  await expect(sequence(page)).toHaveValue("");
  await expect(bed(page).locator("option").first()).toHaveText("Same as Global Plate Type");
  await expect(sequence(page).locator("option").first()).toHaveText("Same as Global Print Sequence");
  await expect(sequence(page).locator("option")).toHaveText(["Same as Global Print Sequence", "By Layer", "By Object"]);

  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.getByRole("button", { name: "Settings panel", exact: true }).click();
  await openSettings(page, 1);
  await expectFits(page, [dialog(page)]);
  const overflow = await page.evaluate(() => ({
    doc: document.documentElement.scrollWidth,
    win: window.innerWidth,
    body: document.querySelector<HTMLElement>(".plate-settings .dialog-body")!.scrollWidth,
    bodyClient: document.querySelector<HTMLElement>(".plate-settings .dialog-body")!.clientWidth,
  }));
  expect(overflow.doc).toBeLessThanOrEqual(overflow.win);
  expect(overflow.body).toBeLessThanOrEqual(overflow.bodyClient);
});

test("global bed type equals plate type keeps the result; a different one drops only that plate", async ({ page }) => {
  test.setTimeout(600_000);
  await open(page, multiBedFixture());
  await choosePrinterOption(page.getByRole("button", { name: "Plate type", exact: true }), "Textured PEI Plate");
  await sliceAll(page);
  await page.getByRole("link", { name: "Prepare" }).click();
  expect(await unsliced(page)).toEqual([]);

  await selectPlateRow(page, 1);
  await openSettings(page, 1);
  await expect(bed(page)).toBeEnabled();
  await bed(page).selectOption("Textured PEI Plate");
  await ok(page);
  await expect(dialog(page)).toHaveCount(0);
  expect(await unsliced(page)).toEqual([]);
  await expect(settingsIcon(page, 1)).toHaveClass(/changed/);

  await openSettings(page, 1);
  await bed(page).selectOption("High Temp Plate");
  await ok(page);
  await expect(dialog(page)).toHaveCount(0);
  expect(await unsliced(page)).toEqual([1]);
  await expect(settingsIcon(page, 2)).not.toHaveClass(/changed/);
});

test("plate print sequence By Object shows the notice and drops only that plate", async ({ page }) => {
  test.setTimeout(600_000);
  await open(page, multiBedFixture());
  await sliceAll(page);
  await page.getByRole("link", { name: "Prepare" }).click();
  await selectPlateRow(page, 1);
  await openSettings(page, 1);
  await sequence(page).selectOption("by object");
  await ok(page);
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.getByTestId("seq-print-info-notice")).toContainText(NOTICE);
  expect(await unsliced(page)).toEqual([1]);
  await expect(settingsIcon(page, 1)).toHaveClass(/changed/);
  await openSettings(page, 1);
  await expect(sequence(page)).toHaveValue("by object");
  await sequence(page).selectOption("by layer");
  await ok(page);
  await expect(page.getByTestId("seq-print-info-notice")).toHaveCount(0);
});

test("switching a failed By Object plate to By Layer clears the plate error", async ({ page }) => {
  test.setTimeout(300_000);
  await open(page, LIST);
  const rows = page.getByTestId("object-list").locator('.object-row[data-list-row^="object:"]');
  const positionX = page.getByRole("textbox", { name: "Position X", exact: true });
  const positionY = page.getByRole("textbox", { name: "Position Y", exact: true });
  await rows.nth(0).locator(".object-name").click();
  const aX = Number(await positionX.inputValue());
  const aY = Number(await positionY.inputValue());
  await rows.nth(1).locator(".object-name").click();
  await positionX.fill(String(aX + 8));
  await positionX.press("Enter");
  await positionY.fill(String(aY));
  await positionY.press("Enter");

  await selectPlateRow(page, 1);
  await openSettings(page, 1);
  await sequence(page).selectOption("by object");
  await ok(page);
  await expect(page.getByTestId("seq-print-info-notice")).toBeVisible();
  await action(page, "Slicing options").click();
  await page.getByRole("menuitemradio", { name: "Slice all" }).click();
  await action(page, "Slice all").click();
  const statusBar = page.getByTestId("status");
  await expect(statusBar).toContainText("Slicing failed:", { timeout: 120_000 });
  await expect(statusBar).toContainText("too close to others");

  await openSettings(page, 1);
  await sequence(page).selectOption("by layer");
  await ok(page);
  await expect(statusBar).not.toContainText("Slicing failed:", { timeout: 20_000 });
  await selectPlateRow(page, 2);
  await selectPlateRow(page, 1);
  await expect(statusBar).not.toContainText("Slicing failed:", { timeout: 20_000 });
});

test("plate settings gear is orange only on the plate that has settings", async ({ page }) => {
  test.setTimeout(120_000);
  await open(page, LIST);
  const plate1 = settingsIcon(page, 1);
  const plate2 = settingsIcon(page, 2);
  expect(await orangePixels(plate1)).toBe(0);
  expect(await orangePixels(plate2)).toBe(0);
  await openSettings(page, 1);
  await sequence(page).selectOption("by object");
  await ok(page);
  await expect(page.getByTestId("seq-print-info-notice")).toBeVisible();
  expect(await orangePixels(plate1)).toBeGreaterThan(0);
  expect(await orangePixels(plate2)).toBe(0);
});

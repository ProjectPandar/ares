// Split painting preservation and remapping (Model.cpp:2233-2360,2978-3040).
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/split-painting/", import.meta.url));
const TWO_PARTS = "tests/parity/split-painting/two-parts-painted.3mf";
const ONE_PART = "tests/parity/split-painting/one-part-shells-painted.3mf";
const ONE_PART_OBJECTS_NATIVE = "tests/parity/split-painting/one-part-shells-objects-native.3mf";

type PaintMap = Map<number, Record<string, string>>;

function paintMaps(archive: Uint8Array): PaintMap[] {
  const entries = unzipSync(archive);
  const maps: PaintMap[] = [];
  for (const [name, bytes] of Object.entries(entries)) {
    if (!name.endsWith(".model")) continue;
    const xml = strFromU8(bytes);
    for (const object of xml.split("<object ").slice(1)) {
      const end = object.indexOf("</object>");
      if (end < 0) continue;
      const body = object.slice(0, end);
      const start = body.indexOf("<triangles>");
      if (start < 0) continue;
      const finish = body.indexOf("</triangles>", start);
      const map: PaintMap = new Map();
      for (const [triangle, part] of body.slice(start, finish).split("<triangle ").slice(1).entries()) {
        const tag = part.slice(0, part.indexOf(">"));
        const attrs: Record<string, string> = {};
        for (const item of tag.split(/\s+/)) {
          const match = /^(paint_[a-z_]+)="([^"]*)"/.exec(item);
          if (match) attrs[match[1]] = match[2];
        }
        if (Object.keys(attrs).length > 0) map.set(triangle, attrs);
      }
      maps.push(map);
    }
  }
  return maps;
}

async function load(page: Page, fixture: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${fixture}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function splitToObjects(page: Page) {
  const row = page.getByTestId("object-list").getByRole("treeitem").nth(1);
  await row.click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await menu.getByRole("menuitem", { name: "To Objects", exact: true }).click();
  await expect(menu).toHaveCount(0);
  const dialog = page.getByRole("dialog", { name: "Object with floating parts was detected" });
  await dialog
    .waitFor({ state: "visible", timeout: 3000 })
    .then(() => dialog.getByRole("button", { name: "No", exact: true }).click())
    .catch(() => undefined);
  await expect(dialog).toHaveCount(0);
}

async function saveProject(page: Page, path: string) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("menuitem", { name: "Save Project", exact: true }).click(),
  ]);
  await download.saveAs(path);
  return new Uint8Array(readFileSync(path));
}

test.beforeEach(() => {
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
});

test("Split to objects on a two-part painted object keeps all four paintings per triangle", async ({ page }) => {
  test.setTimeout(300_000);
  await load(page, TWO_PARTS);
  await splitToObjects(page);
  const saved = await saveProject(page, `${artifacts}two-parts-split.3mf`);
  const actual = paintMaps(saved);
  const expected = paintMaps(new Uint8Array(readFileSync(`${repositoryRoot}${TWO_PARTS}`)));
  expect(actual).toHaveLength(2);
  expect(expected).toHaveLength(2);
  for (const [index, map] of actual.entries()) {
    expect([...map.entries()]).toEqual([...expected[index].entries()]);
    for (const key of ["paint_supports", "paint_seam", "paint_color", "paint_fuzzy_skin"]) {
      expect(
        [...map.values()].some((attrs) => key in attrs),
        `object ${index} ${key}`,
      ).toBe(true);
    }
  }
  writeFileSync(`${artifacts}result.json`, `${JSON.stringify({ fixture: TWO_PARTS, objects: actual.length })}\n`);
});

test("single-part split to objects follows keep_painting off and on", async ({ page }) => {
  test.setTimeout(300_000);
  await load(page, ONE_PART);
  await splitToObjects(page);
  const dropped = paintMaps(await saveProject(page, `${artifacts}one-part-off.3mf`));
  expect(dropped).toHaveLength(2);
  expect(dropped.every((map) => map.size === 0)).toBe(true);

  await page.evaluate(() => {
    const record = JSON.parse(localStorage.getItem("ares.config") ?? "null") ?? {
      version: 1,
      theme: "dark",
      mode: "simple",
      gcodeWindow: true,
      installedPrinters: {},
      printer: null,
      printers: {},
      installedFilaments: [],
      nozzleVolumeTypes: {},
      preferredFilamentMapMode: "Auto For Flush",
    };
    record.preferences = { ...(record.preferences ?? {}), keepPainting: true };
    localStorage.setItem("ares.config", JSON.stringify(record));
  });
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(`${repositoryRoot}${ONE_PART}`);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await splitToObjects(page);
  const kept = paintMaps(await saveProject(page, `${artifacts}one-part-on.3mf`));
  const expected = paintMaps(new Uint8Array(readFileSync(`${repositoryRoot}${ONE_PART_OBJECTS_NATIVE}`)));
  expect(kept).toEqual(expected);
});

import { readFileSync } from "node:fs";
import { basename } from "node:path";
import { fileURLToPath } from "node:url";
import { unzipSync } from "fflate";
import { expect, type Download, type Locator, type Page, type TestInfo } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { discardProject } from "./projectDrop";
import {
  exportStlProbeForLane,
  type ExportStlLane,
  type ExportStlProbe,
  runExportStlProbe,
} from "./fileStlExportOracle";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const fixture = (path: string) => `${repositoryRoot}${path}`;
const stem = (path: string) => basename(path).replace(/\.3mf$/i, "");
const rows = (page: Page) => page.getByTestId("object-list").locator("[data-object-id]");
const lanes: ExportStlLane[] = ["official", "seeded"];

async function load(page: Page, path: string) {
  await page.getByTestId("project-input").setInputFiles(fixture(path));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function loadChanged(page: Page, path: string) {
  await page.getByTestId("project-input").setInputFiles(fixture(path));
  await discardProject(page);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function fileExport(page: Page, label: string): Promise<Download> {
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    (async () => {
      await page.getByRole("button", { name: "File", exact: true }).click();
      await page
        .getByRole("menu", { name: "File", exact: true })
        .getByRole("menuitem", { name: "Export", exact: true })
        .hover();
      await page
        .getByRole("menu", { name: "Export", exact: true })
        .getByRole("menuitem", { name: label, exact: true })
        .click();
    })(),
  ]);
  return download;
}

async function objectExport(row: Locator, page: Page, label: string): Promise<Download> {
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    (async () => {
      await row.click({ button: "right" });
      const menu = page.getByRole("menu", { name: "Object menu" });
      await menu.getByRole("menuitem", { name: "More", exact: true }).click();
      await page.getByRole("menu", { name: "More" }).getByRole("menuitem", { name: label, exact: true }).click();
    })(),
  ]);
  return download;
}

async function editMenu(page: Page, label: string) {
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("menu", { name: "Edit" }).getByRole("menuitem", { name: label, exact: true }).click();
}

function expectProbeFiles(actual: Buffer, probe: ExportStlProbe, multi: boolean) {
  if (!multi) {
    expect(probe.files.size).toBe(1);
    expect(actual.equals(Buffer.from([...probe.files.values()][0]!))).toBe(true);
    return;
  }
  const entries = unzipSync(actual);
  const names = Object.keys(entries).sort();
  expect(names).toEqual([...probe.files.keys()].sort());
  for (const name of names) expect(Buffer.from(entries[name]!).equals(Buffer.from(probe.files.get(name)!))).toBe(true);
}

async function checkBranches(
  page: Page,
  probe: string,
  lane: ExportStlLane,
  path: string,
  prefix: string,
  info: TestInfo,
) {
  const objectRows = rows(page);
  await expect(objectRows).toHaveCount(2);
  const objectProbe = runExportStlProbe(probe!, lane, `${prefix}:object-one:1`, fixture(path), info);
  await objectRows.nth(1).click();
  const single = await objectExport(objectRows.nth(1), page, "Export as one STL...");
  expect(single.suggestedFilename()).toBe(objectProbe.suggested);
  expectProbeFiles(readFileSync((await single.path())!), objectProbe, false);

  const allProbe = runExportStlProbe(probe!, lane, `${prefix}:all-stls`, fixture(path), info);
  const all = await fileExport(page, "Export all objects as STLs...");
  expect(all.suggestedFilename()).toBe(`${stem(path)}_STLs.zip`);
  expectProbeFiles(readFileSync((await all.path())!), allProbe, true);

  await page.keyboard.press("Escape");
  await objectRows.nth(0).click();
  await objectRows.nth(1).click({ modifiers: ["Control"] });
  const multiProbe = runExportStlProbe(probe!, lane, `${prefix}:multi-stls:0:1`, fixture(path), info);
  const multi = await objectExport(objectRows.nth(1), page, "Export as STLs...");
  expect(multi.suggestedFilename()).toBe(`${stem(path)}_STLs.zip`);
  expectProbeFiles(readFileSync((await multi.path())!), multiProbe, true);
}

for (const lane of lanes) {
  test(`window STL exports after edits match the ${lane} Native probe`, async ({ page }, info) => {
    test.setTimeout(600_000);
    const probe = exportStlProbeForLane(lane);
    test.skip(probe === null, `The ${lane} export-STL probe was not provisioned`);
    await page.goto("/");
    await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });

    const cutPath = "tests/parity/window-export/several-parts.3mf";
    await load(page, cutPath);
    await rows(page).nth(0).click();
    await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Cut", exact: true }).click();
    const panel = page.locator(".cut-panel");
    await panel.getByLabel("Cut position", { exact: true }).fill("5");
    await panel.getByRole("button", { name: "Perform cut", exact: true }).click();
    await expect(panel).toHaveCount(0);
    await checkBranches(page, probe!, lane, cutPath, "edit-cut:5", info);

    const splitPath = "tests/parity/window-export/several-parts.3mf";
    await loadChanged(page, splitPath);
    await rows(page).nth(0).click({ button: "right" });
    await page
      .getByRole("menu", { name: "Object menu" })
      .getByRole("menuitem", { name: "Modify", exact: true })
      .click();
    await page.getByRole("menu", { name: "Modify" }).getByRole("menuitem", { name: "To Objects", exact: true }).click();
    await checkBranches(page, probe!, lane, splitPath, "edit-split", info);

    const assemblePath = "tests/parity/window-export/edit-nonzero-three.3mf";
    await loadChanged(page, assemblePath);
    const assembleRows = rows(page);
    await expect(assembleRows).toHaveCount(3);
    await assembleRows.nth(0).click();
    await assembleRows.nth(1).click({ modifiers: ["Control"] });
    await assembleRows.nth(1).click({ button: "right" });
    await page
      .getByRole("menu", { name: "Object menu" })
      .getByRole("menuitem", { name: "Assemble", exact: true })
      .click();
    await checkBranches(page, probe!, lane, assemblePath, "edit-assemble", info);

    const pastePath = "tests/parity/window-export/several-parts.3mf";
    await loadChanged(page, pastePath);
    await rows(page).nth(0).click();
    await editMenu(page, "Copy");
    await editMenu(page, "Paste");
    await checkBranches(page, probe!, lane, pastePath, "edit-paste", info);

    await loadChanged(page, pastePath);
    await rows(page).nth(0).click();
    await page.keyboard.press("ControlOrMeta+k");
    const dialog = page.getByRole("dialog");
    await expect(dialog).toBeVisible();
    await dialog.getByLabel(/Auto arrange plate after cloning/).uncheck();
    await dialog.getByRole("button", { name: "OK", exact: true }).click();
    await expect(dialog).toBeHidden();
    await checkBranches(page, probe!, lane, pastePath, "edit-clone", info);
  });

  test(`window STL File one-file names use the ${lane} Native selection rule`, async ({ page }, info) => {
    test.setTimeout(180_000);
    const probe = exportStlProbeForLane(lane);
    test.skip(probe === null, `The ${lane} export-STL probe was not provisioned`);
    await page.goto("/");
    await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
    const path = "tests/parity/planar-cut/align-front-two-objects.3mf";
    await load(page, path);
    const objectRows = rows(page);
    await expect(objectRows).toHaveCount(2);
    for (const index of [0, 1]) {
      await objectRows.nth(index).click();
      const expected = runExportStlProbe(probe!, lane, `all-one-sel:${index}`, fixture(path), info);
      const download = await fileExport(page, "Export all objects as one STL...");
      expect(download.suggestedFilename()).toBe(expected.suggested);
      expectProbeFiles(readFileSync((await download.path())!), expected, false);
    }
  });
}

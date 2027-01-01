import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { basename } from "node:path";
import { fileURLToPath } from "node:url";
import { unzipSync } from "fflate";
import { expect, type Download, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import {
  exportStlProbeForLane,
  type ExportStlLane,
  type ExportStlProbe,
  runExportStlProbe,
} from "./fileStlExportOracle";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/file-stl-export/", import.meta.url));
const fixture = (path: string) => `${repositoryRoot}${path}`;
const fixtureStem = (path: string) => basename(path).replace(/\.3mf$/i, "");
const lanes: ExportStlLane[] = ["official", "seeded"];
const BOOLEAN_NOTICE = "Unable to perform boolean operation on model meshes. Only positive parts will be exported.";

const fileCases = [
  { name: "one-part", path: "tests/parity/window-export/one-part.3mf" },
  { name: "several-parts", path: "tests/parity/window-export/several-parts.3mf" },
  { name: "nonordinary", path: "tests/parity/window-export/nonordinary.3mf" },
  { name: "split-disconnected", path: "tests/parity/planar-cut/split-disconnected.3mf" },
  { name: "mirrored-instance", path: "tests/parity/window-export/mirrored-instance.3mf" },
  { name: "mirrored-volume", path: "tests/parity/window-export/mirrored-volume.3mf" },
  { name: "rotated", path: "tests/parity/saved-multipart-affine-instances/rotated.3mf" },
  { name: "scaled", path: "tests/parity/saved-multipart-affine-instances/scaled.3mf" },
  { name: "unprintable", path: "tests/parity/partial-volume/nonprintable-inside.3mf" },
  { name: "same-name", path: "tests/parity/planar-cut/align-front-two-objects.3mf" },
  { name: "name-dots", path: "tests/parity/window-export/name-dots.3mf" },
  { name: "affine-combined", path: "tests/parity/window-export/affine-combined.3mf" },
  { name: "modifier-outside", path: "tests/parity/window-export/modifier-outside.3mf" },
  { name: "several-instances", path: "tests/parity/window-export/several-instances.3mf" },
  { name: "negative-volume", path: "tests/parity/window-export/negative-volume.3mf" },
];

async function ready(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
}

async function load(page: Page, path: string) {
  await page.getByTestId("project-input").setInputFiles(fixture(path));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function pickFileExport(page: Page, label: string): Promise<Download> {
  const file = page.getByRole("button", { name: "File", exact: true });
  const menu = page.getByRole("menu", { name: "File", exact: true });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    (async () => {
      await file.click();
      await menu.getByRole("menuitem", { name: "Export", exact: true }).hover();
      await page
        .getByRole("menu", { name: "Export", exact: true })
        .getByRole("menuitem", { name: label, exact: true })
        .click();
    })(),
  ]);
  return download;
}

async function downloadBytes(download: Download) {
  return readFileSync((await download.path())!);
}

function expectProbeBytes(actual: Buffer, probe: ExportStlProbe, multi: boolean) {
  if (!multi) {
    expect(probe.files.size, `${probe.mode} native file count`).toBe(1);
    expect(actual.equals(Buffer.from([...probe.files.values()][0]))).toBe(true);
    return;
  }
  const entries = unzipSync(actual);
  const names = Object.keys(entries).sort();
  expect(names).toEqual([...probe.files.keys()].sort());
  for (const name of names) {
    expect(Buffer.from(entries[name]).equals(Buffer.from(probe.files.get(name)!))).toBe(true);
  }
}

async function objectRows(page: Page) {
  return page.getByTestId("object-list").locator("[data-object-id]");
}

async function menuExport(page: Page, label: string): Promise<Download> {
  const menu = page.getByRole("menu", { name: "Object menu" });
  await menu.getByRole("menuitem", { name: "More", exact: true }).click();
  const more = page.getByRole("menu", { name: "More" });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    more.getByRole("menuitem", { name: label, exact: true }).click(),
  ]);
  return download;
}

for (const lane of lanes) {
  test(`window STL File menu exports match the ${lane} Native probe`, async ({ page }, info) => {
    test.setTimeout(300_000);
    const probe = exportStlProbeForLane(lane);
    test.skip(probe === null, `The ${lane} export-STL probe was not provisioned`);
    rmSync(artifacts, { recursive: true, force: true });
    mkdirSync(artifacts, { recursive: true });
    await ready(page);
    const results: unknown[] = [];
    for (const item of fileCases) {
      const path = fixture(item.path);
      await load(page, item.path);
      for (const multi of [false, true]) {
        const mode = multi ? "all-stls" : "all-one";
        const expected = runExportStlProbe(probe!, lane, mode, path, info);
        const label = multi ? "Export all objects as STLs..." : "Export all objects as one STL...";
        const download = await pickFileExport(page, label);
        const stem = fixtureStem(item.path);
        expect(download.suggestedFilename()).toBe(multi ? `${stem}_STLs.zip` : expected.suggested);
        const bytes = await downloadBytes(download);
        expectProbeBytes(bytes, expected, multi);
        const notice = page.getByTestId("export-notice");
        if (expected.notices.length > 0) {
          await expect(notice).toContainText(expected.notices[0]!);
          expect(expected.notices).toEqual([BOOLEAN_NOTICE]);
        } else {
          await expect(notice).toHaveCount(0);
        }
        results.push({
          fixture: item.name,
          mode,
          fileName: download.suggestedFilename(),
          bytes: bytes.length,
          notices: expected.notices,
        });
      }
    }
    writeFileSync(`${artifacts}file-${lane}.json`, `${JSON.stringify(results, null, 2)}\n`);
  });

  test(`window STL object and multi-selection exports match the ${lane} Native probe`, async ({ page }, info) => {
    test.setTimeout(300_000);
    const probe = exportStlProbeForLane(lane);
    test.skip(probe === null, `The ${lane} export-STL probe was not provisioned`);
    rmSync(artifacts, { recursive: true, force: true });
    mkdirSync(artifacts, { recursive: true });
    await ready(page);
    const results: unknown[] = [];

    const singlePath = "tests/parity/window-export/several-parts.3mf";
    await load(page, singlePath);
    let rows = await objectRows(page);
    await rows.nth(0).click({ button: "right" });
    let menu = page.getByRole("menu", { name: "Object menu" });
    const objectDownload = await menuExport(page, "Export as one STL...");
    const objectProbe = runExportStlProbe(probe!, lane, "object-one:0", fixture(singlePath), info);
    expect(objectDownload.suggestedFilename()).toBe(objectProbe.suggested);
    expectProbeBytes(await downloadBytes(objectDownload), objectProbe, false);
    results.push({ mode: "object-one:0", bytes: (await downloadBytes(objectDownload)).length });

    const multiPath = "tests/parity/planar-cut/align-front-two-objects.3mf";
    await load(page, multiPath);
    rows = await objectRows(page);
    await expect(rows).toHaveCount(2);
    await rows.nth(0).click();
    await rows.nth(1).click({ modifiers: ["Control"] });
    await rows.nth(1).click({ button: "right" });
    menu = page.getByRole("menu", { name: "Object menu" });
    await menu.getByRole("menuitem", { name: "More", exact: true }).click();
    const more = page.getByRole("menu", { name: "More" });
    await expect(more.getByRole("menuitem", { name: "Export as one STL...", exact: true })).toBeEnabled();
    const multiOne = await menuExport(page, "Export as one STL...");
    const multiOneProbe = runExportStlProbe(probe!, lane, "multi-one:0:1", fixture(multiPath), info);
    expect(multiOne.suggestedFilename()).toBe(multiOneProbe.suggested);
    expectProbeBytes(await downloadBytes(multiOne), multiOneProbe, false);
    results.push({ mode: "multi-one:0:1", bytes: (await downloadBytes(multiOne)).length });

    await page.keyboard.press("Escape");
    await rows.nth(0).click();
    await rows.nth(1).click({ modifiers: ["Control"] });
    await rows.nth(1).click({ button: "right" });
    menu = page.getByRole("menu", { name: "Object menu" });
    await menu.getByRole("menuitem", { name: "More", exact: true }).click();
    const moreMulti = page.getByRole("menu", { name: "More" });
    await expect(moreMulti.getByRole("menuitem", { name: "Export as STLs...", exact: true })).toBeEnabled();
    const multiStls = await menuExport(page, "Export as STLs...");
    expect(multiStls.suggestedFilename()).toBe(`${fixtureStem(multiPath)}_STLs.zip`);
    const multiStlsProbe = runExportStlProbe(probe!, lane, "multi-stls:0:1", fixture(multiPath), info);
    expectProbeBytes(await downloadBytes(multiStls), multiStlsProbe, true);
    results.push({ mode: "multi-stls:0:1", bytes: (await downloadBytes(multiStls)).length });

    const instancePath = "tests/parity/planar-cut/clone-two-instance.3mf";
    await load(page, instancePath);
    rows = await objectRows(page);
    await rows.nth(0).getByRole("button", { name: "Toggle parts", exact: true }).click();
    const instanceRow = page
      .getByTestId("object-list")
      .getByRole("treeitem")
      .filter({ hasText: /^Instance 1$/ });
    await instanceRow.click({ button: "right" });
    const instanceMenu = page.getByRole("menu", { name: "Instance menu", exact: true });
    await expect(
      instanceMenu.getByRole("menuitem", { name: "Set as An Individual Object", exact: true }),
    ).toBeEnabled();
    results.push({ mode: "single-full-instance", menu: "instance" });

    writeFileSync(`${artifacts}selection-${lane}.json`, `${JSON.stringify(results, null, 2)}\n`);
  });
}

test("window STL name cleaning skips a path the probe filesystem refuses", async ({ page }, info) => {
  const probe = exportStlProbeForLane("official");
  test.skip(probe === null, "The official export-STL probe was not provisioned");
  test.setTimeout(120_000);
  await ready(page);
  const path = "tests/parity/window-export/name-refused.3mf";
  await load(page, path);
  const expected = runExportStlProbe(probe!, "official", "all-stls", fixture(path), info);
  expect(expected.files.size).toBe(0);
  const downloads: string[] = [];
  page.on("download", (download) => downloads.push(download.suggestedFilename()));
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page
    .getByRole("menu", { name: "File", exact: true })
    .getByRole("menuitem", { name: "Export", exact: true })
    .hover();
  await page
    .getByRole("menu", { name: "Export", exact: true })
    .getByRole("menuitem", { name: "Export all objects as STLs...", exact: true })
    .click();
  await expect.poll(() => downloads).toEqual([]);
});

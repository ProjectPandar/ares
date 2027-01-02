import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename } from "node:path";
import { fileURLToPath } from "node:url";
import { unzipSync } from "fflate";
import { expect, type Download, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { exportDrcProbeForLane, runExportDrcProbe, type ExportDrcProbe } from "./fileDrcExportOracle";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/file-drc-export/", import.meta.url));
const fixture = (path: string) => `${repositoryRoot}${path}`;
const fixtureStem = (path: string) => basename(path).replace(/\.3mf$/i, "");
const BOOLEAN_NOTICE = "Unable to perform boolean operation on model meshes. Only positive parts will be exported.";

const fixtures = [
  { name: "one-part", path: "tests/parity/window-export/one-part.3mf" },
  { name: "several-parts", path: "tests/parity/window-export/several-parts.3mf" },
  { name: "several-instances", path: "tests/parity/window-export/several-instances.3mf" },
  { name: "negative-volume", path: "tests/parity/window-export/negative-volume.3mf" },
];
const bitsCases = [0, 8, 24];

async function ready(page: Page, bits: number) {
  await page.addInitScript((drcBits) => {
    const key = "ares.config";
    const current = localStorage.getItem(key);
    if (current === null) return;
    const config = JSON.parse(current) as { preferences?: Record<string, unknown> };
    config.preferences = { ...(config.preferences ?? {}), drcBits };
    localStorage.setItem(key, JSON.stringify(config));
  }, bits);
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

function expectProbeBytes(actual: Buffer, probe: ExportDrcProbe, multi: boolean) {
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
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    menu.getByRole("menuitem", { name: label, exact: true }).click(),
  ]);
  return download;
}

for (const lane of ["official"] as const) {
  test(`window DRC File menu exports match the ${lane} Native probe`, async ({ page }, info) => {
    test.setTimeout(900_000);
    const probe = exportDrcProbeForLane(lane);
    test.skip(probe === null, `The ${lane} export-DRC probe was not provisioned`);
    mkdirSync(artifacts, { recursive: true });
    const results: unknown[] = [];
    for (const bits of [...bitsCases, 30]) {
      await ready(page, bits);
      // At the upper limit the original's encoder needs 21 GB for several parts: one part covers it.
      for (const item of bits === 30 ? fixtures.slice(0, 1) : fixtures) {
        const path = fixture(item.path);
        await load(page, item.path);
        for (const multi of [false, true]) {
          const mode = `drc:${multi ? "all-stls" : "all-one"}:${bits}`;
          const expected = runExportDrcProbe(probe!, lane, mode, path, info);
          const label = multi ? "Export all objects as DRCs…" : "Export all objects as one DRC…";
          const download = await pickFileExport(page, label);
          const stem = fixtureStem(item.path);
          expect(download.suggestedFilename()).toBe(multi ? `${stem}_DRCs.zip` : expected.suggested);
          const bytes = await downloadBytes(download);
          expectProbeBytes(bytes, expected, multi);
          const notice = page.getByTestId("export-notice");
          if (expected.notices.length > 0) {
            await expect(notice).toContainText(expected.notices[0]!);
            expect(expected.notices).toEqual([BOOLEAN_NOTICE]);
          } else {
            await expect(notice).toHaveCount(0);
          }
          results.push({ fixture: item.name, bits, mode, fileName: download.suggestedFilename(), bytes: bytes.length });
        }
      }
    }
    writeFileSync(`${artifacts}file-${lane}.json`, `${JSON.stringify(results, null, 2)}\n`);
  });

  test(`window DRC object and multi-selection exports match the ${lane} Native probe`, async ({ page }, info) => {
    test.setTimeout(900_000);
    const probe = exportDrcProbeForLane(lane);
    test.skip(probe === null, `The ${lane} export-DRC probe was not provisioned`);
    mkdirSync(artifacts, { recursive: true });
    const results: unknown[] = [];
    for (const bits of bitsCases) {
      await ready(page, bits);
      const singlePath = "tests/parity/window-export/several-parts.3mf";
      await load(page, singlePath);
      let rows = await objectRows(page);
      await rows.nth(0).click({ button: "right" });
      const objectDownload = await menuExport(page, "Export as one DRC...");
      const objectProbe = runExportDrcProbe(probe!, lane, `drc:object-one:${bits}:0`, fixture(singlePath), info);
      expect(objectDownload.suggestedFilename()).toBe(objectProbe.suggested);
      expectProbeBytes(await downloadBytes(objectDownload), objectProbe, false);
      results.push({ mode: "object-one:0", bits, bytes: (await downloadBytes(objectDownload)).length });

      const multiPath = "tests/parity/planar-cut/align-front-two-objects.3mf";
      await load(page, multiPath);
      rows = await objectRows(page);
      await expect(rows).toHaveCount(2);
      await rows.nth(0).click();
      await rows.nth(1).click({ modifiers: ["Control"] });
      await rows.nth(1).click({ button: "right" });
      const menu = page.getByRole("menu", { name: "Object menu" });
      await expect(menu.getByRole("menuitem", { name: "Export as one DRC...", exact: true })).toBeEnabled();
      const multiOne = await menuExport(page, "Export as one DRC...");
      const multiOneProbe = runExportDrcProbe(probe!, lane, `drc:multi-one:${bits}:0:1`, fixture(multiPath), info);
      expect(multiOne.suggestedFilename()).toBe(multiOneProbe.suggested);
      expectProbeBytes(await downloadBytes(multiOne), multiOneProbe, false);
      results.push({ mode: "multi-one:0:1", bits, bytes: (await downloadBytes(multiOne)).length });

      await page.keyboard.press("Escape");
      await rows.nth(0).click();
      await rows.nth(1).click({ modifiers: ["Control"] });
      await rows.nth(1).click({ button: "right" });
      const menuAgain = page.getByRole("menu", { name: "Object menu" });
      await expect(menuAgain.getByRole("menuitem", { name: "Export as DRCs...", exact: true })).toBeEnabled();
      const multiDrcs = await menuExport(page, "Export as DRCs...");
      expect(multiDrcs.suggestedFilename()).toBe(`${fixtureStem(multiPath)}_DRCs.zip`);
      const multiDrcsProbe = runExportDrcProbe(probe!, lane, `drc:multi-stls:${bits}:0:1`, fixture(multiPath), info);
      expectProbeBytes(await downloadBytes(multiDrcs), multiDrcsProbe, true);
      results.push({ mode: "multi-stls:0:1", bits, bytes: (await downloadBytes(multiDrcs)).length });
    }
    writeFileSync(`${artifacts}selection-${lane}.json`, `${JSON.stringify(results, null, 2)}\n`);
  });
}

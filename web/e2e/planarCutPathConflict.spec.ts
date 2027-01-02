import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { planeRequest, runCut } from "./cutProbe";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const prism = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-prism.3mf", import.meta.url));
const names = ["cut-prism.stl", "cut-prism.stl"];
const noticePattern = /path conflict/i;
const extrusion = /^G1 [^;\n]*\b[XY]-?\d[^;\n]*\bE\d/m;

type Case = "both" | "separated";
type Conflict = {
  objectNames: [string, string];
  bottomZMm: number;
  layer?: number;
  objectIds?: [number | null, number | null];
  instanceIds?: [number | null, number | null];
};
type Receipt = {
  sourcePin: string;
  mode: Case;
  towerPresent: boolean;
  tbbLanes: number;
  gcodeBytes: number;
  pathConflict: Conflict | null;
};

function nativeSlice(mode: Case, info: TestInfo): { receipt: Receipt; project: string } {
  const probe = oraclePath("ARES_ORCA_CUT_PLANE_BIN", "Orca Cut chain probe", "tools/chain-probe/cut-plane.nix");
  test.skip(probe === null, "Orca Cut chain probe was not provisioned");
  const request = planeRequest({
    plane: { center: [135.5, 136, 5], rotation_degrees: [0, 0, 0] },
    upper: { keep: true, place_on_cut: true, flip: false },
    lower: { keep: true, place_on_cut: false, flip: false },
    snap: { space: 0.3, bulge: 0.15 },
    slice: true,
    ...(mode === "separated" ? { move_lower: [40, 0, 0] as [number, number, number] } : {}),
  });
  const { receipt, project } = runCut(probe!, prism, request, info);
  const conflict = receipt.path_conflict;
  const gcodePath = receipt.gcode_path;
  if (typeof gcodePath !== "string") throw new Error("slice receipt has no gcode_path");
  const gcode = readFileSync(gcodePath, "utf8");
  expect(gcode).toMatch(extrusion);
  const mapped: Receipt = {
    sourcePin: receipt.source_pin,
    mode,
    towerPresent: false,
    tbbLanes: 1,
    gcodeBytes: gcode.length,
    pathConflict: conflict ? { objectNames: conflict.object_names, bottomZMm: conflict.bottom_z } : null,
  };
  if (mode === "both") {
    expect(mapped.pathConflict, "Native detects a path conflict in the overlapping halves").not.toBeNull();
    expect([...mapped.pathConflict!.objectNames].sort()).toEqual(names);
    expect(Number.isFinite(mapped.pathConflict!.bottomZMm)).toBe(true);
    expect(mapped.pathConflict!.bottomZMm).toBeGreaterThanOrEqual(0);
  } else {
    expect(mapped.pathConflict, "Native detects no conflict after separating the same two halves").toBeNull();
  }
  return { receipt: mapped, project };
}

let server: PreviewServer;
test.use({ firstRunConfig: false });
test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "planar-cut-path-conflict-page");
  await build({
    root,
    logLevel: "warn",
    build: {
      outDir,
      emptyOutDir: true,
      target: "es2022",
      chunkSizeWarningLimit: 16_000,
    },
  });
  server = await preview({
    root,
    logLevel: "warn",
    build: { outDir },
    preview: { host: "127.0.0.1", port: 0 },
  });
});
test.afterAll(async () => server?.close());

type SessionPage = {
  load(bytes: number[], name: string): Promise<unknown>;
  sliceWithConflict(plate: number): Promise<{ pathConflict: Conflict | null; gcode: string }>;
};

async function browserSlice(page: Page, project: string) {
  await page.goto(server.resolvedUrls!.local[0]);
  await expect(page.getByTestId("ready")).toHaveText("ready", {
    timeout: 60_000,
  });
  return page.evaluate(
    async ({ bytes, name }) => {
      const plater = (window as unknown as { plater: SessionPage }).plater;
      await plater.load(bytes, name);
      return plater.sliceWithConflict(1);
    },
    { bytes: [...readFileSync(project)], name: project.split("/").at(-1)! },
  );
}

async function sliceAndDownload(page: Page, project: string, info: TestInfo) {
  await page.addInitScript((config) => localStorage.setItem("ares.config", JSON.stringify(config)), {
    ...FIRST_RUN_CONFIG,
    installedPrinters: {
      Snapmaker: { "Snapmaker U1": ["0.4"] },
      ...FIRST_RUN_CONFIG.installedPrinters,
    },
    printer: "Snapmaker U1 (0.4 nozzle)",
  });
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({
    timeout: 60_000,
  });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", {
    timeout: 120_000,
  });
  const button = page.getByRole("button", {
    name: "Export G-code file",
    exact: true,
  });
  await expect(button).toBeEnabled();
  const [download] = await Promise.all([page.waitForEvent("download"), button.click()]);
  expect(download.suggestedFilename()).toMatch(
    new RegExp(
      `^${project
        .split("/")
        .at(-1)!
        .replace(/\.3mf$/, "")
        .replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}_PETG_[\\d.]+g_(?:<1s|\\d+[dhms])+\\.gcode$`,
    ),
  );
  const saved = info.outputPath("download.gcode");
  await download.saveAs(saved);
  expect(readFileSync(saved, "utf8")).toMatch(extrusion);
}

test("reports the conflicting objects in order and their bottom Z on a completed slice", async ({ page }, info) => {
  const { receipt, project } = nativeSlice("both", info);
  const slice = await browserSlice(page, project);
  expect(slice.gcode).toMatch(extrusion);
  expect(slice.pathConflict, "browser slice carries the Native conflict pair and bottom Z").toMatchObject(
    receipt.pathConflict!,
  );
  expect(slice.pathConflict!.layer, "viewer layer index at bottom Z").toBeGreaterThanOrEqual(0);
  expect(slice.pathConflict!.objectIds!.every((id) => id !== null)).toBe(true);
  expect(slice.pathConflict!.instanceIds!.every((id) => id !== null)).toBe(true);
});

test("shows the path conflict without blocking a G-code download", async ({ page }, info) => {
  const { receipt, project } = nativeSlice("both", info);
  await sliceAndDownload(page, project, info);
  const notice = page.getByRole("status").filter({ hasText: noticePattern });
  await expect(notice).toBeVisible();
  await expect(notice).toHaveAttribute("data-level", "serious");
  await expect(notice).toContainText("Serious warning:\nConflicts of G-code paths have been found at layer ");
  for (const name of receipt.pathConflict!.objectNames) await expect(notice).toContainText(name);
  const height = (await notice.innerText()).match(/Z = (\d+(?:\.\d+)?)mm\b/);
  expect(height, "the visible notice includes the conflict height in millimeters").not.toBeNull();
  expect(Number(height![1])).toBeCloseTo(receipt.pathConflict!.bottomZMm, 2);
  const jump = notice.getByRole("button", { name: `Jump to [${receipt.pathConflict!.objectNames[1]}]`, exact: true });
  await expect(jump).toBeVisible();
  await jump.click();
  await expect(page).toHaveURL(/\/prepare$/);
  await notice.getByRole("button", { name: "Close", exact: true }).click();
  await expect(notice).toHaveCount(0);
});

test("slices and downloads the separated halves without a path conflict", async ({ page }, info) => {
  const { receipt, project } = nativeSlice("separated", info);
  const slice = await browserSlice(page, project);
  expect(slice.gcode).toMatch(extrusion);
  expect(slice.pathConflict).toMatchObject(receipt.pathConflict!);
  await sliceAndDownload(page, project, info);
  await expect(page.getByRole("status").filter({ hasText: noticePattern })).toHaveCount(0);
});

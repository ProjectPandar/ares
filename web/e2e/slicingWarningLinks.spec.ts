import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/slicing-warning-links/", import.meta.url));
const CANTILEVER = `${root}tests/parity/ordered-slicing-warnings/cantilever-with-gap.3mf`;
const BELT = `${root}tests/parity/belt-brim-fallback/auto-brim-on-first-plate.3mf`;
const BELT_BOTH = `${root}tests/parity/belt-brim-fallback/auto-brim-on-both-plates.3mf`;

function allowedCpu() {
  return /^Cpus_allowed_list:\s*(\d+)/m.exec(readFileSync("/proc/self/status", "utf8"))![1];
}

function patched(source: string, changes: Record<string, string>, name: string, model?: (xml: string) => string) {
  mkdirSync(artifacts, { recursive: true });
  const entries = unzipSync(readFileSync(source));
  const config = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  for (const [key, value] of Object.entries(changes)) config[key] = value;
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(config));
  if (model) entries["3D/3dmodel.model"] = strToU8(model(strFromU8(entries["3D/3dmodel.model"])));
  const path = `${artifacts}${name}`;
  writeFileSync(path, zipSync(entries));
  return path;
}

type NativeResult = { validation: string[]; slicing: string[]; stderr: string; status: number | null };

function renamed(source: string, name: string) {
  mkdirSync(artifacts, { recursive: true });
  const entries = unzipSync(readFileSync(source));
  entries["Metadata/model_settings.config"] = strToU8(
    strFromU8(entries["Metadata/model_settings.config"])
      .replaceAll("cube-plate-1.stl", "same-name.stl")
      .replaceAll("cube-plate-2.stl", "same-name.stl"),
  );
  const path = `${artifacts}${name}`;
  writeFileSync(path, zipSync(entries));
  return path;
}

function native(project: string, plate: number, leg: "official" | "seeded"): NativeResult | null {
  const reference =
    leg === "official"
      ? oraclePath("ORCA_APPDIR", "the official OrcaSlicer extraction", "scripts/orca-parity.sh")
      : oraclePath("ORCA_REPLAY_BIN", "the seeded OrcaSlicer replay", "scripts/orca-seeded-parity.sh");
  if (!reference) return null;
  const work = mkdtempSync(`${tmpdir()}/ares-web-links-${leg}-`);
  mkdirSync(`${work}/out`, { recursive: true });
  const script = leg === "official" ? "orca-parity.sh" : "orca-seeded-parity.sh";
  const run = spawnSync(
    `${root}scripts/${script}`,
    ["--debug", "2", "--outputdir", "out", "--slice", String(plate), project],
    {
      cwd: work,
      encoding: "utf8",
      env: {
        ...process.env,
        ORCA_REPLAY_SEED: "0",
        ORCA_REPLAY_CPU: allowedCpu(),
        ORCA_JOB_APPDIR: `${work}/app`,
        ORCA_250_JOB_APPDIR: `${work}/app`,
        TMPDIR: work,
      },
    },
  );
  const log = readFileSync(`${work}/00000.log`, "utf8");
  const validation = log
    .split("\n")
    .filter((line) => line.startsWith("got warnings: "))
    .map((line) => line.slice("got warnings: ".length));
  const report = JSON.parse(readFileSync(`${work}/out/result.json`, "utf8")) as {
    warnings?: { text?: string }[];
    sliced_plates?: { warning_message?: string }[];
  };
  const slicing = (report.warnings ?? []).map((warning) => warning.text ?? "").filter(Boolean);
  const plateWarning = report.sliced_plates?.[0]?.warning_message;
  if (plateWarning) slicing.push(plateWarning);
  return { validation, slicing, stderr: (run.stderr ?? "").trimEnd(), status: run.status };
}

function bothLanes(project: string, plate: number, expectError: boolean): NativeResult {
  const lanes = (["official", "seeded"] as const)
    .map((leg) => native(project, plate, leg))
    .filter((value): value is NativeResult => value !== null);
  expect(lanes.length, "at least one Native lane is configured").toBeGreaterThan(0);
  for (const lane of lanes) {
    expect(lane).toEqual(lanes[0]);
    if (expectError) expect(lane.status).not.toBe(0);
    else expect([0, 156]).toContain(lane.status);
  }
  return lanes[0];
}

async function open(page: Page, project: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

const warnings = (page: Page) => page.getByTestId("slice-warning");
const errorNotice = (page: Page) => warnings(page).filter({ has: page.locator("p", { hasText: /^Error:/ }) });
const close = (notice: ReturnType<typeof warnings>) => notice.getByRole("button", { name: "Close", exact: true });

test("plain validation error keeps its exact text and link", async ({ page }) => {
  test.setTimeout(300_000);
  const project = patched(CANTILEVER, { layer_height: "0.9" }, "cantilever-layer-height.3mf");
  const nativeError = bothLanes(project, 1, true).stderr;
  expect(nativeError).toBe("Layer height cannot exceed nozzle diameter.");
  await open(page, project);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText(`Slicing failed: ${nativeError}`, { timeout: 120_000 });
  const notice = errorNotice(page);
  await expect(notice).toHaveCount(1);
  await expect(notice.locator("p")).toHaveText(`Error:\n${nativeError}`);
  await expect(notice).toHaveAttribute("data-level", "error");
  await expect(
    notice.getByRole("button", { name: "Jump to [cantilever-with-gap] (layer_height)", exact: true }),
  ).toBeVisible();
  await notice.getByRole("button", { name: "Jump to [cantilever-with-gap] (layer_height)", exact: true }).click();
  await expect(page).toHaveURL(/#\/prepare$/);
  await expect(page.getByTestId("object-list").locator('[data-object-id="2"]')).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expect(page.getByTestId("object-process-settings")).toBeVisible();
  await expect(page.getByTestId("object-process-settings").locator('[data-option="layer_height"]')).toBeFocused();
  await expect(notice).toHaveCount(1);
  await close(notice).click();
  await expect(warnings(page)).toHaveCount(0);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText(`Slicing failed: ${nativeError}`, { timeout: 120_000 });
  await expect(errorNotice(page).locator("p")).toHaveText(`Error:\n${nativeError}`);
});

test("validation warning link selects the object and focuses its setting", async ({ page }) => {
  test.setTimeout(300_000);
  const expected = bothLanes(BELT, 1, false);
  const text = expected.validation[0];
  expect(text).toContain("Belt printers support outer and inner brim only.");
  await open(page, BELT);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  const notice = warnings(page).filter({ hasText: text });
  await expect(notice.locator("p")).toHaveText(`WARNING:\n${text}`);
  const link = notice.getByRole("button", { name: "Jump to [cube-plate-1.stl] (brim_type)", exact: true });
  await expect(link).toBeVisible();
  await link.click();
  await expect(page).toHaveURL(/#\/prepare$/);
  await expect(page.getByTestId("object-list").locator('[data-object-id="2"]')).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expect(page.getByTestId("object-process-settings")).toBeVisible();
  const field = page.getByTestId("object-process-settings").locator('[data-option="brim_type"]');
  await expect(field).toBeVisible();
  await expect(field).toBeFocused();
  await expect(notice).toHaveCount(1);
  await close(notice).click();
  await expect(warnings(page)).toHaveCount(0);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  await expect(warnings(page).filter({ hasText: text }).locator("p")).toHaveText(`WARNING:\n${text}`);
});

test("support warning link selects the object; print-step warning has no link", async ({ page }) => {
  test.setTimeout(300_000);
  const expected = bothLanes(CANTILEVER, 1, false);
  const support = expected.slicing.find((text) => text.includes("floating"));
  expect(support).toBeTruthy();
  await open(page, CANTILEVER);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  const notice = warnings(page).filter({ hasText: support! });
  await expect(notice.getByRole("button", { name: "Jump to [cantilever-with-gap]", exact: true })).toBeVisible();
  await expect(
    warnings(page)
      .filter({ hasText: "The object has empty layers between " })
      .getByRole("button", { name: /^Jump to/ }),
  ).toHaveCount(0);
  await notice.getByRole("button", { name: "Jump to [cantilever-with-gap]", exact: true }).click();
  await expect(page).toHaveURL(/#\/prepare$/);
  await expect(page.getByTestId("object-list").locator('[data-object-id="2"]')).toHaveAttribute(
    "aria-selected",
    "true",
  );
});

test("validation warning stays visible beside a later custom G-code error", async ({ page }) => {
  test.setTimeout(300_000);
  const project = patched(BELT, { layer_change_gcode: "{ares_missing_variable}" }, "belt-custom-gcode.3mf");
  const expectedWarning = bothLanes(BELT, 1, false).validation[0];
  const nativeError = bothLanes(project, 1, true).stderr;
  expect(nativeError).toContain("Failed to generate G-code for invalid custom G-code.");
  await open(page, project);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText(`Slicing failed: ${nativeError}`, { timeout: 120_000 });
  await expect(errorNotice(page).locator("p")).toHaveText(`Error:\n${nativeError}`);
  await expect(errorNotice(page).getByRole("button", { name: /^Jump to/ })).toHaveCount(0);
  const warning = warnings(page).filter({ hasText: expectedWarning });
  await expect(warning.locator("p")).toHaveText(`WARNING:\n${expectedWarning}`);
  await warning.getByRole("button", { name: "Jump to [cube-plate-1.stl] (brim_type)", exact: true }).click();
  await expect(page.getByTestId("object-process-settings").locator('[data-option="brim_type"]')).toBeFocused();
  await expect(errorNotice(page).locator("p")).toHaveText(`Error:\n${nativeError}`);
  await close(warning).click();
  await expect(warnings(page)).toHaveCount(1);
  await expect(errorNotice(page)).toHaveCount(1);
});

test("printer option link opens the printer settings page", async ({ page }) => {
  test.setTimeout(300_000);
  const project = patched(CANTILEVER, { layer_change_gcode: "g92 e0" }, "cantilever-g92.3mf");
  const nativeError = bothLanes(project, 1, true).stderr;
  expect(nativeError).toContain("layer_change_gcode");
  await open(page, project);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText(`Slicing failed: ${nativeError}`, { timeout: 120_000 });
  const notice = errorNotice(page);
  await notice.getByRole("button", { name: "Jump to (layer_change_gcode)", exact: true }).click();
  await expect(page.getByRole("dialog", { name: "Printer settings" })).toBeVisible();
  await expect(page.locator('[data-option="layer_change_gcode"]')).toBeFocused();
});

test("same-name objects on two plates keep the target identity and plate warnings", async ({ page }) => {
  test.setTimeout(300_000);
  const project = renamed(BELT_BOTH, "same-name-both-plates.3mf");
  const expected = bothLanes(project, 2, false);
  const text = expected.validation[0];
  await open(page, project);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await page
    .getByRole("treeitem", { name: /^Plate 2\b/ })
    .locator(".object-name")
    .click();
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  const notice = warnings(page).filter({ hasText: text });
  await expect(notice.locator("p")).toHaveText(`WARNING:\n${text}`);
  await notice.getByRole("button", { name: "Jump to [same-name.stl] (brim_type)", exact: true }).click();
  await expect(page).toHaveURL(/#\/prepare$/);
  await expect(page.getByTestId("object-list").locator('[data-object-id="3"]')).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expect(page.getByTestId("object-list").locator('[data-object-id="2"]')).toHaveAttribute(
    "aria-selected",
    "false",
  );
  await page
    .getByRole("treeitem", { name: /^Plate 1\b/ })
    .locator(".object-name")
    .click();
  await expect(warnings(page).filter({ hasText: text }).locator("p")).toHaveText(`WARNING:\n${text}`);
});

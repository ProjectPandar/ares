import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { chooseProjectDrop } from "./projectDrop";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";

const root = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/slicing-warning-jumps/", import.meta.url));
const CANTILEVER = `${root}tests/parity/ordered-slicing-warnings/cantilever-with-gap.3mf`;
const BELT = `${root}tests/parity/belt-brim-fallback/auto-brim-on-first-plate.3mf`;
const BELT_BOTH = `${root}tests/parity/belt-brim-fallback/auto-brim-on-both-plates.3mf`;

function allowedCpu() {
  return /^Cpus_allowed_list:\s*(\d+)/m.exec(readFileSync("/proc/self/status", "utf8"))![1];
}

function patched(source: string, changes: Record<string, string>, name: string) {
  mkdirSync(artifacts, { recursive: true });
  const entries = unzipSync(readFileSync(source));
  const config = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  for (const [key, value] of Object.entries(changes)) config[key] = value;
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(config));
  const path = `${artifacts}${name}`;
  writeFileSync(path, zipSync(entries));
  return path;
}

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

function native(project: string, plate: number, leg: "official" | "seeded") {
  const reference =
    leg === "official"
      ? oraclePath("ORCA_APPDIR", "the official OrcaSlicer extraction", "scripts/orca-parity.sh")
      : oraclePath("ORCA_REPLAY_BIN", "the seeded OrcaSlicer replay", "scripts/orca-seeded-parity.sh");
  if (!reference) return null;
  const work = mkdtempSync(`${tmpdir()}/ares-web-jumps-${leg}-`);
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
  return { validation, stderr: (run.stderr ?? "").trimEnd(), status: run.status };
}

function bothLanes(project: string, plate: number, expectError: boolean) {
  const lanes = (["official", "seeded"] as const)
    .map((leg) => native(project, plate, leg))
    .filter((value): value is NonNullable<ReturnType<typeof native>> => value !== null);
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
const dialog = (page: Page, name: string) => page.getByRole("dialog", { name });

async function sliceError(page: Page, project: string, name: string) {
  const projectPath = patched(CANTILEVER, { layer_change_gcode: "g92 e0" }, name);
  const error = bothLanes(projectPath, 1, true).stderr;
  expect(error).toContain("layer_change_gcode");
  await open(page, projectPath);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText(`Slicing failed: ${error}`, { timeout: 120_000 });
  return { projectPath, error };
}

test("printer option jump selects its page once and leaves other tabs clickable", async ({ page }) => {
  test.setTimeout(300_000);
  await sliceError(page, CANTILEVER, "cantilever-g92-tabs.3mf");
  await errorNotice(page).getByRole("button", { name: "Jump to (layer_change_gcode)", exact: true }).click();
  const printer = dialog(page, "Printer settings");
  await expect(printer).toBeVisible();
  await expect(printer.getByRole("tab", { name: "Machine G-code", exact: true })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expect(page.locator('[data-option="layer_change_gcode"]')).toBeFocused();
  await printer.getByRole("tab", { name: "Basic information", exact: true }).click();
  await expect(printer.getByRole("tab", { name: "Basic information", exact: true })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expect(printer.getByRole("tab", { name: "Machine G-code", exact: true })).toHaveCount(0);
});

test("process option jump opens the sidebar drawer at 320px and shows the field", async ({ page }) => {
  test.setTimeout(300_000);
  await page.setViewportSize({ width: 320, height: 800 });
  const project = patched(CANTILEVER, { layer_height: "0.9" }, "cantilever-layer-height-drawer.3mf");
  const error = bothLanes(project, 1, true).stderr;
  await open(page, project);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText(`Slicing failed: ${error}`, { timeout: 120_000 });
  await errorNotice(page)
    .getByRole("button", { name: "Jump to [cantilever-with-gap] (layer_height)", exact: true })
    .click();
  const sidebar = page.getByTestId("sidebar");
  await expect(sidebar).toHaveAttribute("data-open", "true");
  await expect(sidebar).toBeVisible();
  const field = page.getByTestId("object-process-settings").locator('[data-option="layer_height"]');
  await expect(field).toBeVisible();
  await expect(field).toBeFocused();
  await expect(field).toBeInViewport();
});

test("printer jump clears on close and reopens fresh; hidden page stays hidden", async ({ page }) => {
  test.setTimeout(300_000);
  await sliceError(page, CANTILEVER, "cantilever-g92-reopen.3mf");
  const link = errorNotice(page).getByRole("button", { name: "Jump to (layer_change_gcode)", exact: true });
  await link.click();
  const printer = dialog(page, "Printer settings");
  await expect(printer).toBeVisible();
  await expect(page.locator('[data-option="layer_change_gcode"]')).toBeFocused();
  await printer.getByRole("button", { name: "Close", exact: true }).click();
  await expect(printer).toBeHidden();
  await page.getByRole("button", { name: "Edit printer settings" }).click();
  await expect(printer).toBeVisible();
  await expect(printer.getByRole("tab", { name: "Basic information", exact: true })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expect(printer.getByRole("tab", { name: "Machine G-code", exact: true })).toHaveCount(0);
  await expect(page.locator('[data-option="layer_change_gcode"]')).toHaveCount(0);
  await printer.getByRole("button", { name: "Close", exact: true }).click();
  await expect(printer).toBeHidden();
  await link.click();
  await expect(printer).toBeVisible();
  await expect(printer.getByRole("tab", { name: "Machine G-code", exact: true })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expect(page.locator('[data-option="layer_change_gcode"]')).toBeFocused();
});

test("selecting another object clears the object jump and returning does not focus again", async ({ page }) => {
  test.setTimeout(300_000);
  const project = renamed(BELT_BOTH, "same-name-jump-clear.3mf");
  const expected = bothLanes(project, 2, false);
  const text = expected.validation[0];
  await open(page, project);
  await page.getByRole("link", { name: "Prepare", exact: true }).click();
  await page
    .getByRole("treeitem", { name: /^Plate 2\b/ })
    .locator(".object-name")
    .click();
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  const link = warnings(page)
    .filter({ hasText: text })
    .getByRole("button", { name: "Jump to [same-name.stl] (brim_type)", exact: true });
  await link.click();
  const field = page.getByTestId("object-process-settings").locator('[data-option="brim_type"]');
  await expect(field).toBeFocused();
  await link.click();
  await expect(field).toBeFocused();
  await page
    .getByRole("treeitem", { name: /^Plate 1\b/ })
    .locator(".object-name")
    .click();
  await page.getByTestId("object-list").locator('[data-object-id="2"]').click();
  await page
    .getByRole("treeitem", { name: /^Plate 2\b/ })
    .locator(".object-name")
    .click();
  await page.getByTestId("object-list").locator('[data-object-id="3"]').click();
  // The object tab keeps its page (Tab::restore_last_select_item, Tab.cpp:7994-8000); a jump focuses within two frames.
  await expect(field).toBeVisible();
  await page.evaluate(
    () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(done)))),
  );
  await expect(field).not.toBeFocused();
});

test("loading another project clears the old jump", async ({ page }) => {
  test.setTimeout(300_000);
  const expected = bothLanes(BELT, 1, false);
  const text = expected.validation[0];
  await open(page, BELT);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  await warnings(page)
    .filter({ hasText: text })
    .getByRole("button", { name: "Jump to [cube-plate-1.stl] (brim_type)", exact: true })
    .click();
  await expect(page.getByTestId("object-process-settings").locator('[data-option="brim_type"]')).toBeFocused();
  await page.getByTestId("import-input").setInputFiles(CANTILEVER);
  await chooseProjectDrop(page, "Open as project");
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByTestId("object-list").locator('[data-object-id="2"]').click();
  await expect(page.getByTestId("object-process-settings")).toHaveCount(0);
  await expect(page.locator('[data-option="brim_type"]')).toHaveCount(0);
});
test("a jump focuses once and typing in other fields keeps focus and text", async ({ page }) => {
  test.setTimeout(300_000);
  const expected = bothLanes(BELT, 1, false);
  const text = expected.validation[0];
  await open(page, BELT);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  const link = warnings(page)
    .filter({ hasText: text })
    .getByRole("button", { name: "Jump to [cube-plate-1.stl] (brim_type)", exact: true });
  await link.click();
  const panel = page.getByTestId("object-process-settings");
  const brim = panel.locator('[data-option="brim_type"]');
  await expect(brim).toBeFocused();
  await link.click();
  await expect(brim).toBeFocused();
  const brimWidth = panel.locator('[data-option="brim_width"]');
  await brimWidth.click();
  await brimWidth.fill("");
  await brimWidth.pressSequentially("0.25");
  await page.waitForTimeout(250);
  await expect(brimWidth).toBeFocused();
  await expect(brimWidth).toHaveValue("0.25");
  const positionX = page.getByRole("textbox", { name: "Position X", exact: true });
  await positionX.click();
  await positionX.fill("12.5");
  await page.waitForTimeout(250);
  await expect(positionX).toBeFocused();
  await expect(positionX).toHaveValue("12.5");
});

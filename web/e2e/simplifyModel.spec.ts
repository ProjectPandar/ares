import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { downloadProjectFile } from "./projectDownload";
import { strFromU8, unzipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { oraclePath, runParityNextest } from "./oracleEnv";
import { normalize } from "./orcaGcode";
import { savedGuiConfigLines } from "./platerOracle";
import { withoutCliGroups } from "./platerExport";
import { shownTab } from "./shownTab";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const fixture = `${repositoryRoot}tests/parity/summary/time-cost.3mf`;
const toolFixture = `${repositoryRoot}tests/parity/object-layer-profiles/dome.3mf`;
const generator = `${repositoryRoot}tests/parity/simplify-model/prepare.py`;
const artifacts = fileURLToPath(new URL("../../target/web-e2e/simplify-model/", import.meta.url));
const panel = (page: Page) => page.getByRole("region", { name: "Simplify", exact: true });
const count = (page: Page) => panel(page).getByTestId("simplify-count");
const status = (page: Page) => page.getByTestId("status");

function fresh(name: string) {
  const work = `${artifacts}${name}/`;
  mkdirSync(work, { recursive: true });
  return work;
}

function objectTriangles(project: string) {
  const entries = unzipSync(readFileSync(project));
  return Object.keys(entries)
    .filter((name) => name.startsWith("3D/Objects/") && name.endsWith(".model"))
    .map((name) => (strFromU8(entries[name]).match(/<triangle /g) ?? []).length)
    .reduce((sum, value) => sum + value, 0);
}

async function saveProject(page: Page, path: string) {
  await downloadProjectFile(page, path);
}

async function sliceAndExport(page: Page, path: string) {
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 240_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download", { timeout: 180_000 }),
    page.getByRole("navigation").getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  await download.saveAs(path);
  await page.getByRole("link", { name: "Prepare" }).click();
}

async function openMenu(page: Page) {
  const row = page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "fixed.stl" }).first();
  await row.click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu).toBeVisible();
  return menu;
}

async function openSimplify(page: Page) {
  const menu = await openMenu(page);
  await menu.getByRole("menuitem", { name: "Modify", exact: true }).click();
  const item = page
    .getByRole("menu", { name: "Modify", exact: true })
    .getByRole("menuitem", { name: "Simplify Model", exact: true });
  await expect(item).toBeEnabled();
  await item.click();
  await expect(panel(page)).toBeVisible();
}

async function waitForResult(page: Page, differsFrom?: string) {
  await expect
    .poll(
      async () => {
        const text = (await count(page).innerText()).trim();
        return (
          text !== differsFrom &&
          text !== "" &&
          !(await panel(page).getByRole("button", { name: "Apply" }).isDisabled())
        );
      },
      { timeout: 120_000 },
    )
    .toBe(true);
  return (await count(page).innerText()).trim();
}

function expectNativeSlice(capture: string, saved: string) {
  if (!oraclePath("ARES_ORCA_NATIVE_BIN", "the Native OrcaSlicer binary", "web-native-250.env")) return;
  const nativeRoot = mkdtempSync(`${tmpdir()}/ares-web-simplify-`);
  try {
    runParityNextest(
      repositoryRoot,
      "test(runner::web_simplify_model::browser_simplify_model_matches_native_on_the_saved_project)",
      {
        ...process.env,
        ARES_BROWSER_GCODE: capture,
        ARES_BROWSER_PROJECT: saved,
        ARES_GUI_CONFIG_LINES: savedGuiConfigLines(saved, "Creality"),
        ARES_REQUIRE_ORCA: "1",
        ARES_PARITY_ARTIFACT_ROOT: nativeRoot,
      },
    );
  } catch (error) {
    const { stdout, stderr } = error as { stdout: string; stderr: string };
    throw new Error(`Native on ${saved} differs from ${capture} (artifacts ${nativeRoot})\n${stdout}\n${stderr}`, {
      cause: error,
    });
  }
}

test("Simplify Model previews by level and ratio, cancels unchanged, applies and undoes as one step", async ({
  page,
}, info) => {
  test.setTimeout(600_000);
  page.setDefaultTimeout(60_000);
  const work = fresh("tool");
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Creality models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(toolFixture);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });
  await openSimplify(page);
  await expect(panel(page).getByRole("heading", { name: "Simplify" })).toBeVisible();
  await expect(count(page)).toHaveText("936");
  await expect(panel(page).getByRole("combobox", { name: "Detail level" })).toHaveValue("4");
  await expect(panel(page).getByRole("combobox", { name: "Detail level" }).locator("option:checked")).toHaveText(
    "Extra low",
  );
  await expect(panel(page).getByRole("checkbox", { name: "Show wireframe" })).not.toBeChecked();
  const first = await waitForResult(page, "936");
  expect(Number(first)).toBeLessThan(936);

  // Detail level changes the preview; in detail mode the count and ratio follow the result.
  await panel(page).getByRole("combobox", { name: "Detail level" }).selectOption("1");
  await expect.poll(async () => (await count(page).innerText()).trim(), { timeout: 120_000 }).not.toBe(first);
  const high = (await count(page).innerText()).trim();
  await panel(page).getByRole("radio", { name: "Decimate ratio" }).check();
  await panel(page).getByRole("slider", { name: "Decimate ratio" }).fill("25");
  await expect(count(page)).toHaveText("702");
  await waitForResult(page);
  await panel(page).getByRole("button", { name: "Cancel" }).click();
  await expect(panel(page)).toHaveCount(0);
  const cancelled = `${work}cancelled.3mf`;
  await saveProject(page, cancelled);
  expect(objectTriangles(cancelled)).toBe(936);

  // Reopening resets the ratio to 50 % for the new volume and keeps the mode and slider position.
  await openSimplify(page);
  await expect(panel(page).getByRole("combobox", { name: "Detail level" })).toHaveValue("1");
  await expect(panel(page).getByRole("radio", { name: "Decimate ratio" })).toBeChecked();
  await expect(panel(page).getByRole("slider", { name: "Decimate ratio" })).toHaveValue("50");
  await panel(page).getByRole("slider", { name: "Decimate ratio" }).fill("25");
  await expect(count(page)).toHaveText("702");
  await waitForResult(page);
  // Show wireframe is off initially and can be switched on while previewing.
  await expect(panel(page).getByRole("checkbox", { name: "Show wireframe" })).not.toBeChecked();
  await panel(page).getByRole("checkbox", { name: "Show wireframe" }).check();
  await expect(panel(page).getByRole("checkbox", { name: "Show wireframe" })).toBeChecked();
  await expect(panel(page).getByRole("button", { name: "Apply" })).toBeEnabled();
  await panel(page).getByRole("button", { name: "Apply" }).click();
  await expect(panel(page)).toHaveCount(0);

  const saved = `${work}simplified.3mf`;
  await saveProject(page, saved);
  expect(objectTriangles(saved)).toBe(702);
  const capture = `${work}browser.gcode`;
  await sliceAndExport(page, capture);
  const savedConfig = JSON.parse(strFromU8(unzipSync(readFileSync(saved))["Metadata/project_settings.config"]));
  const nativePath = `${work}ares.gcode`;
  execFileSync(`${repositoryRoot}target/release/ares`, ["slice", "--plate", "1", "-o", nativePath, saved]);
  const expected = withoutCliGroups(readFileSync(nativePath, "utf8"), {
    full_fff_config: JSON.stringify(savedConfig),
  });
  expect(normalize(readFileSync(capture, "utf8"), "Ares"), "browser G-code matches the Ares CLI").toBe(
    normalize(expected, "Ares"),
  );
  expectNativeSlice(capture, saved);
  writeFileSync(`${work}result.json`, `${JSON.stringify({ high, savedTriangles: 702 })}\n`);

  // One undo restores the original mesh.
  await shownTab(page).getByTestId("viewport").waitFor();
  await page.keyboard.press("ControlOrMeta+z");
  await expect
    .poll(async () => {
      const undone = `${work}undone.3mf`;
      await saveProject(page, undone);
      return objectTriangles(undone);
    })
    .toBe(936);
  info.annotations.push({ type: "note", description: `preview high=${high}` });
});

test("a generated 1M+ triangle mesh shows the suggestion, opens Simplify, and the page responds while it runs", async ({
  page,
}, info) => {
  test.setTimeout(600_000);
  page.setDefaultTimeout(60_000);
  // The result never reaches the page, so the run lasts until Cancel however slow the click below is.
  await page.addInitScript(() => {
    const onmessage = Object.getOwnPropertyDescriptor(Worker.prototype, "onmessage")!;
    Object.defineProperty(Worker.prototype, "onmessage", {
      ...onmessage,
      set(this: Worker, handler: (event: MessageEvent) => void) {
        onmessage.set!.call(this, (event: MessageEvent) => {
          if ((event.data as { kind?: string }).kind !== "done") handler(event);
        });
      },
    });
  });
  const work = fresh("notice");
  const huge = `${work}huge.3mf`;
  execFileSync(process.env.ARES_PYTHON_BIN ?? "python3", ["-I", generator, "708", fixture, huge]);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(huge);
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 180_000 });
  const notice = page.getByTestId("simplify-notice");
  await expect(notice).toBeVisible({ timeout: 60_000 });
  await expect(notice).toContainText(
    "Processing model 'ksr_fdmtest_v4.drc' with more than 1M triangles could be slow. It is highly recommended to simplify the model.",
  );
  await notice.getByRole("button", { name: "Simplify model", exact: true }).click();
  await expect(panel(page)).toBeVisible();
  await expect(notice).toHaveCount(0);
  await expect(panel(page).getByTestId("simplify-running")).toHaveAttribute("data-running", "true", {
    timeout: 120_000,
  });
  // The separate worker computes; a click elsewhere on the page is handled while it runs.
  await page.getByRole("button", { name: "File", exact: true }).click();
  await expect(page.getByRole("menu", { name: "File", exact: true })).toBeVisible({ timeout: 5_000 });
  await expect(panel(page).getByTestId("simplify-running")).toHaveAttribute("data-running", "true");
  await page.getByRole("button", { name: "File", exact: true }).click();
  await panel(page).getByRole("button", { name: "Cancel" }).click();
  await expect(panel(page)).toHaveCount(0);
  info.annotations.push({ type: "note", description: "1,002,528 triangle generated mesh" });
});

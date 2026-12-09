// Opening a project composes its settings over the selected presets: every key a slot's
// `different_settings_to_system` column does not list comes from that slot's system preset
// (`PresetBundle::load_config_file_config`, `PresetBundle.cpp:6158,6314,6325`, through
// `Preset::load_external_config`, `Preset.cpp:1090-1118`, replacing at `:1113`).
import { mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { oraclePath, runParityNextest } from "./oracleEnv";
import { savedGuiConfigLines } from "./platerOracle";
import { sessionRefreshProject } from "./sessionRefreshProject";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/session-preset-refresh/", import.meta.url));

const status = (page: Page) => page.getByTestId("status");
/** The notebook's SideButtons. */
const action = (page: Page, name: string) => page.getByRole("navigation").getByRole("button", { name, exact: true });

const fresh = (name: string) => {
  const directory = `${artifacts}${name}/`;
  rmSync(directory, { recursive: true, force: true });
  mkdirSync(directory, { recursive: true });
  return directory;
};

async function installBambu(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Printer preset", exact: true }).click();
  await page.getByRole("option", { name: "Select/Remove printers (system presets)" }).click();
  const wizard = page.getByRole("dialog", { name: "Printer Selection" });
  await wizard.getByRole("checkbox", { name: "All Bambu Lab models", exact: true }).check();
  await wizard.getByRole("button", { name: "Confirm" }).click();
  await expect(wizard).toHaveCount(0, { timeout: 60_000 });
}

/** The project sliced and saved, as its own G-code capture and saved project. */
async function sliceAndSave(page: Page, work: string, records: "recorded" | "unrecorded") {
  await installBambu(page);
  await page.getByTestId("import-input").setInputFiles(sessionRefreshProject(`${work}refresh.3mf`, records));
  await expect(status(page)).toHaveText("Ready to slice", { timeout: 60_000 });

  await action(page, "Slice plate").click();
  await expect(status(page)).toContainText("Slice complete", { timeout: 240_000 });
  const [gcodeDownload] = await Promise.all([
    page.waitForEvent("download"),
    action(page, "Export G-code file").click(),
  ]);
  const capture = `${work}refresh_plate_1.gcode`;
  await gcodeDownload.saveAs(capture);

  await page.getByRole("link", { name: "Prepare" }).click();
  await page.getByRole("button", { name: "File", exact: true }).click();
  const [projectDownload] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("menuitem", { name: "Save Project", exact: true }).click(),
  ]);
  const saved = `${work}saved.3mf`;
  await projectDownload.saveAs(saved);
  return { capture, saved };
}

/** The saved project's Native slice against the browser's own capture, byte for byte. */
function compareWithNative(capture: string, saved: string) {
  const source = "the parity oracle environment (web-native-250.env)";
  if (!oraclePath("ARES_ORCA_NATIVE_BIN", "the Native OrcaSlicer binary", source)) return;
  const nativeRoot = mkdtempSync(`${tmpdir()}/ares-web-session-refresh-`);
  try {
    runParityNextest(
      repositoryRoot,
      "test(runner::web_session_preset_refresh::browser_session_matches_native_on_the_saved_project)",
      {
        ...process.env,
        ARES_BROWSER_GCODE: capture,
        ARES_BROWSER_PROJECT: saved,
        ARES_GUI_CONFIG_LINES: savedGuiConfigLines(saved),
        ARES_REQUIRE_ORCA: "1",
        ARES_PARITY_ARTIFACT_ROOT: nativeRoot,
      },
    );
  } catch (error) {
    const { stdout, stderr } = error as { stdout: string; stderr: string };
    throw new Error(
      `Native on ${saved} differs from ${capture} (Native artifacts ${nativeRoot})\n${stdout}\n${stderr}`,
      { cause: error },
    );
  }
}

const thumbnails = (capture: string) =>
  readFileSync(capture, "utf8")
    .split("\n")
    .filter((line) => line.startsWith("; thumbnails = "));

test("a printer setting the project does not record comes from its system preset", async ({ page }) => {
  test.setTimeout(600_000);
  const { capture, saved } = await sliceAndSave(page, fresh("recorded"), "recorded");
  // No Bambu machine profile sets `thumbnails`, so the printer's system value is the registered default
  // (`PrintConfig.cpp:8598-8603`). The comma-space spelling is the load's own
  // (`PrintConfigDef::handle_legacy_composite`, `PrintConfig.cpp:10046-10073`), which a refreshed key leaves behind.
  expect(thumbnails(capture)).toEqual(["; thumbnails = 48x48/PNG,300x300/PNG"]);
  compareWithNative(capture, saved);
});

test("a project that records no change takes its printer's system thumbnails text", async ({ page }) => {
  test.setTimeout(600_000);
  const { capture, saved } = await sliceAndSave(page, fresh("unrecorded"), "unrecorded");
  // The plater refreshes a project that records nothing too: the key set is never empty
  // (`PresetBundle::project_different_keys`, `PresetBundle.cpp:5520-5532`), and the refresh follows the load's rewrite
  // (`Preset.cpp:1106-1113`). The Native reference takes this line from the plater's load of the saved project.
  expect(thumbnails(capture)).toEqual(["; thumbnails = 48x48/PNG,300x300/PNG"]);
  compareWithNative(capture, saved);
});

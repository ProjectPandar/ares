import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { browserGcodeForHeadlessComparison } from "./browserHeadlessGcode";
import { oraclePath, runParityNextest } from "./oracleEnv";
import { normalize } from "./orcaGcode";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));

/**
 * Compares a browser G-code capture and the saved project with Native and the Ares core on the same
 * bytes. The runner test slices the saved project with Native and with the core API/CLI, checks that
 * the core result equals Native, and writes both G-code files and the re-saved ticks for the spec.
 */
export async function expectLayerTicksOracle(page: Page, capture: string, saved: string) {
  const source = "the parity oracle environment (web-native-250.env)";
  if (!oraclePath("ARES_ORCA_NATIVE_BIN", "the Native OrcaSlicer binary", source)) return;
  const root = mkdtempSync(`${tmpdir()}/ares-web-ticks-`);
  const reference = `${root}/native.plater.gcode`;
  const corePath = `${root}/core.gcode`;
  try {
    runParityNextest(
      repositoryRoot,
      "test(runner::web_layer_ticks::browser_layer_ticks_match_native_on_the_saved_project)",
      {
        ...process.env,
        ARES_BROWSER_GCODE: capture,
        ARES_BROWSER_PROJECT: saved,
        ARES_NATIVE_GCODE_OUT: reference,
        ARES_CORE_GCODE_OUT: corePath,
        ARES_REQUIRE_ORCA: "1",
        ARES_PARITY_ARTIFACT_ROOT: root,
      },
    );
  } catch (error) {
    const { stdout, stderr } = error as { stdout: string; stderr: string };
    throw new Error(`Native/core on ${saved} differs from ${capture} (artifacts ${root})\n${stdout}\n${stderr}`, {
      cause: error,
    });
  }
  // `ConfigBase::load_from_json` canonicalizes `thumbnails` with `, ` when the saved project is loaded;
  // a preset slice composes the FullPrintConfig default without that load step, so compare the definitions.
  const thumbnails = (gcode: string) =>
    gcode.replace(/^; thumbnails = (.+)$/gm, (_, value: string) => `; thumbnails = ${value.replace(/,\s+/g, ",")}`);
  const referenceGcode = thumbnails(normalize(readFileSync(reference, "utf8"), "OrcaSlicer"));
  const core = thumbnails(normalize(readFileSync(corePath, "utf8"), "Ares"));
  const browser = await browserGcodeForHeadlessComparison(
    page,
    thumbnails(normalize(readFileSync(capture, "utf8"), "Ares")),
    referenceGcode,
  );
  writeFileSync(`${root}/browser.comparable.gcode`, browser);
  expect(browser === referenceGcode, `browser G-code equals Native on ${saved} (artifacts ${root})`).toBe(true);
  expect(browser === core, `browser G-code equals the core result on ${saved} (artifacts ${root})`).toBe(true);
}

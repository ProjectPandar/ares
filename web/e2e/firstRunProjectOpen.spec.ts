// A first-run browser, only Custom installed, opens a Bambu Lab project as the GUI does with the same install state:
// no system preset refreshes it (Preset.cpp:1095-1105, 3053-3061). See
// docs/architecture/web-first-run-custom-only-reference.md.
import { copyFileSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { normalize } from "./orcaGcode";
import { configLine, orcaPlate } from "./platerOracle";
import { openedSelection } from "./selectedPresetLines";
import { nativeConfigDef } from "./settingsOracle";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const orca = process.env.ORCA_SLICER_DIR ?? `${repositoryRoot}OrcaSlicer/`;
const fixture = (name: string) => `${repositoryRoot}tests/parity/bbl-type1-tower/${name}`;

/** The quoted names of the C++ initializer `anchor` opens on line `line` of `file`, without its comments. */
function upstreamList(file: string, line: number, anchor: string) {
  const lines = readFileSync(`${orca}${file}`, "utf8").split("\n");
  expect(lines[line - 1]?.startsWith(anchor), `${file}:${line} opens ${anchor}`).toBe(true);
  const rest = [lines[line - 1].slice(anchor.length), ...lines.slice(line)].join("\n");
  const body = rest
    .slice(0, rest.indexOf("};"))
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/\/\/.*$/gm, "");
  const names = new Set(Array.from(body.matchAll(/"([a-z0-9_]+)"/g), (match) => match[1]));
  expect(names.size, `${file}:${line} lists keys`).toBeGreaterThan(0);
  return names;
}

/**
 * The keys whose config lines come from the GUI's full_fff_config: full_fff_config composes every filament key from
 * each filament preset (PresetBundle.cpp:5724-5760), and Print::apply reduces only filament_options_with_variant
 * (PrintApply.cpp:1452-1455); the CLI keeps a project's stored or single-entry vectors instead.
 */
function guiHeldKeys() {
  const filament = upstreamList(
    "src/libslic3r/Preset.cpp",
    1524,
    "static std::vector<std::string> s_Preset_filament_options {",
  );
  const variant = upstreamList(
    "src/libslic3r/PrintConfig.cpp",
    10153,
    "std::set<std::string> filament_options_with_variant = {",
  );
  return new Set([...filament].filter((key) => !variant.has(key)));
}

/** `gcode` split into its config lines of `held` keys and everything else. */
function split(gcode: string, held: Set<string>) {
  const lines = gcode.split("\n");
  const start = lines.indexOf("; CONFIG_BLOCK_START");
  const end = lines.indexOf("; CONFIG_BLOCK_END");
  const isHeld = (line: string, index: number) =>
    index > start && index < end && held.has(line.slice(2, line.indexOf(" = ")));
  return {
    held: lines.filter(isHeld),
    rest: lines.filter((line, index) => !isHeld(line, index)).join("\n"),
  };
}

const keyOf = (line: string) => line.slice(2, line.indexOf(" = "));

for (const [name, printer] of [
  ["two-categories.3mf", "X1C"],
  ["h2c-0.8-right-tpu.3mf", "two-nozzle H2C"],
] as const) {
  test(`a first-run browser slices an opened ${printer} project like OrcaSlicer with only Custom installed`, async ({
    page,
  }, info) => {
    test.setTimeout(600_000);
    const opened = info.outputPath(name);
    copyFileSync(fixture(name), opened);

    await page.goto("/");
    await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
    await page.getByTestId("import-input").setInputFiles(opened);
    await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
    await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
    await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 300_000 });
    const [download] = await Promise.all([
      page.waitForEvent("download"),
      page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
    ]);
    await download.saveAs(info.outputPath("browser.gcode"));
    const browser = normalize(readFileSync(info.outputPath("browser.gcode"), "utf8"), "Ares");
    writeFileSync(info.outputPath("browser.normalized.gcode"), browser);

    const selection = openedSelection(opened, `${info.outputPath("gui")}/`);
    test.skip(selection === null, "OrcaSlicer preset selection probe unavailable");
    const gui = JSON.parse(selection!.full_fff_config) as Record<string, unknown>;
    const held = guiHeldKeys();
    const ours = split(browser, held);

    const keys = ours.held.map(keyOf);
    expect(
      keys.filter((key) => !(key in gui)),
      "the GUI holds every filament key the browser prints",
    ).toEqual([]);
    const defs = nativeConfigDef(repositoryRoot);
    const expected = keys.map((key) => configLine(defs, key, gui[key]));
    writeFileSync(info.outputPath("gui-held-lines.txt"), `${expected.join("\n")}\n`);
    expect(ours.held, "the filament config lines are the GUI's full_fff_config").toEqual(expected);

    for (const leg of ["official", "seeded"] as const) {
      const native = orcaPlate(opened, 1, leg, opened, "custom");
      test.skip(native === null, `${leg} OrcaSlicer unavailable`);
      writeFileSync(info.outputPath(`native-${leg}.normalized.gcode`), native!);
      const theirs = split(native!, held);
      expect(theirs.held.map(keyOf), `${leg} OrcaSlicer prints the same filament keys`).toEqual(keys);
      expect(ours.rest === theirs.rest, `the browser slice equals ${leg} OrcaSlicer outside the filament lines`).toBe(
        true,
      );
    }
  });
}

// A first-run browser, only Custom installed, opens a Bambu Lab project as the GUI does with the same install state:
// no system preset refreshes it (Preset.cpp:1095-1105, 3053-3061). See
// docs/architecture/web-first-run-custom-only-reference.md.
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { disableFileAccess, seedFirstRun, test } from "./failureDiagnostics";
import { normalize } from "./orcaGcode";
import { configLine, orcaPlate } from "./platerOracle";
import { PROJECT_CONFIG } from "./presetSelectOracle";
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
    1506,
    "static std::vector<std::string> s_Preset_filament_options {",
  );
  const variant = upstreamList(
    "src/libslic3r/PrintConfig.cpp",
    10190,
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

/**
 * Fixture `name` at `out` with `options` in its project config, as Save project stores them: the Filament Track
 * Switch flags come from live device sync (Plater.cpp:2509-2514) and are saved with the project config
 * (Plater.cpp:20493, 20638; bbs_3mf.cpp:8199-8204).
 */
function savedWith(name: string, out: string, options: Record<string, string>) {
  const entries = unzipSync(readFileSync(fixture(name)));
  const config = JSON.parse(strFromU8(entries[PROJECT_CONFIG])) as Record<string, unknown>;
  Object.assign(config, options);
  entries[PROJECT_CONFIG] = strToU8(JSON.stringify(config));
  writeFileSync(out, zipSync(entries));
  return out;
}

/** The normalized G-code the browser exports after opening `project` and slicing its plate, saved under `out`. */
async function sliceOpened(page: Page, project: string, out: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 300_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  await download.saveAs(`${out}browser.gcode`);
  const gcode = normalize(readFileSync(`${out}browser.gcode`, "utf8"), "Ares");
  writeFileSync(`${out}browser.normalized.gcode`, gcode);
  return gcode;
}

for (const [name, printer, saved] of [
  ["two-categories.3mf", "X1C", undefined],
  ["h2c-0.8-right-tpu.3mf", "two-nozzle H2C", undefined],
  ["h2c-0.8-right-tpu.3mf", "two-nozzle H2C saved with a ready filament track switch", { has_filament_switcher: "1" }],
] as const) {
  test(`a first-run browser slices an opened ${printer} project like OrcaSlicer with only Custom installed`, async ({
    page,
  }, info) => {
    test.setTimeout(600_000);
    const opened = info.outputPath(name);
    if (saved) savedWith(name, opened, saved);
    else copyFileSync(fixture(name), opened);

    const browser = await sliceOpened(page, opened, `${info.outputPath("")}/`);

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

// Opening a project clears its saved Filament Track Switch flags (Plater.cpp:8952-8958), so the GUI's opened state is
// the one of the same project saved with them off. See docs/architecture/2026-12-10-loaded-project-filament-switch-flags.md.
for (const option of ["has_filament_switcher", "enable_filament_dynamic_map"]) {
  test(`a first-run browser slices a two-head H2C project saved with ${option} on like the project saved with it off`, async ({
    browser,
  }, info) => {
    test.setTimeout(900_000);
    const name = "h2c-0.6-two-heads.3mf";
    const off = { has_filament_switcher: "0", enable_filament_dynamic_map: "0" };
    const slices: string[] = [];
    for (const [state, options] of [
      ["off", off],
      ["on", { ...off, [option]: "1" }],
    ] as const) {
      const out = `${info.outputPath(state)}/`;
      mkdirSync(out, { recursive: true });
      const project = savedWith(name, `${out}${name}`, options);
      const context = await browser.newContext();
      await seedFirstRun(context);
      await disableFileAccess(context);
      slices.push(await sliceOpened(await context.newPage(), project, out));
      await context.close();
    }
    expect(slices[1] === slices[0], `the slice with ${option} on equals the slice with it off`).toBe(true);

    const selection = openedSelection(`${info.outputPath("on")}/${name}`, `${info.outputPath("gui")}/`);
    test.skip(selection === null, "OrcaSlicer preset selection probe unavailable");
    const gui = JSON.parse(selection!.full_fff_config) as Record<string, unknown>;
    expect(
      [gui.has_filament_switcher, gui.enable_filament_dynamic_map],
      "the GUI opens the project with both flags off",
    ).toEqual(["0", "0"]);
  });
}

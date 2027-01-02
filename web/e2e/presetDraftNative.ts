// Whole-G-code reference for preset draft specs: the original 2.5.5 window path (preset-select probe
// with the same BBL wizard vendors as the page, GUI project options, then Native --slice 0).
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { normalize } from "./orcaGcode";
import { withoutCliGroups } from "./platerExport";
import { nativeSelection } from "./presetSelectOracle";
import { browserGcodeForHeadlessComparison } from "./browserHeadlessGcode";
import type { Page } from "@playwright/test";
import { cstyle, setConfigLine, withGuiProjectOptions, withSelectedPresets } from "./selectedPresetLines";

const root = fileURLToPath(new URL("../../", import.meta.url));
const CONFIG = "Metadata/project_settings.config";

export async function expectNative(
  capture: string,
  saved: string,
  directory: string,
  options?: { selection?: ReturnType<typeof nativeSelection>; page?: Page },
) {
  const selection =
    options?.selection ??
    nativeSelection(process.env.ARES_ORCA_PRESET_SELECT_BIN!, `${directory}selection/`, saved, ["BBL"]);
  const full = JSON.parse(selection.full_fff_config) as Record<string, unknown>;
  const entries = unzipSync(readFileSync(saved));
  const savedConfig = JSON.parse(strFromU8(entries[CONFIG]!)) as Record<string, unknown>;
  const differences = full.different_settings_to_system ?? savedConfig.different_settings_to_system;
  const comparison = withGuiProjectOptions(saved, selection, `${directory}reference/`);
  const nativeDir = `${directory}native/`;
  mkdirSync(nativeDir, { recursive: true });
  execFileSync(`${root}scripts/orca-parity.sh`, ["--slice", "0", "--outputdir", nativeDir, comparison], {
    cwd: root,
    encoding: "utf8",
  });
  const native = readFileSync(`${nativeDir}plate_1.gcode`, "utf8");
  const lines = withSelectedPresets(normalize(native, "OrcaSlicer"), selection).split("\n");
  const expected = full.different_settings_to_system as string[] | undefined;
  setConfigLine(lines, "different_settings_to_system", expected ? cstyle(expected) : undefined);
  const inherits = full.inherits_group as string[] | undefined;
  setConfigLine(lines, "inherits_group", inherits ? cstyle(inherits) : undefined);
  // The command line prints the project's text as its load rewrites it (PrintConfig.cpp:10083-10108); the window
  // slices the value of its selected printer.
  setConfigLine(lines, "thumbnails", full.thumbnails as string);
  // The window loads the presets inside the project before its config selects them (Plater.cpp:9460, 9642); the
  // probe has none and names a filament it doesn't know after the file.
  const inside = Object.keys(entries)
    .filter((name) => /^Metadata\/filament_settings_\d+\.config$/.test(name))
    .map((name) => (JSON.parse(strFromU8(entries[name]!)) as { name: string }).name);
  const own = savedConfig.filament_settings_id as string[];
  const filaments = (full.filament_settings_id as string[]).map((name, slot) =>
    inside.includes(own[slot]!) ? own[slot]! : name,
  );
  setConfigLine(lines, "filament_settings_id", cstyle(filaments));
  const reference = withoutCliGroups(lines.join("\n"), {
    ...selection,
    full_fff_config: JSON.stringify({
      ...full,
      ...(differences ? { different_settings_to_system: differences } : {}),
    }),
  });
  const browser = normalize(readFileSync(capture, "utf8"), "Ares");
  const comparable = options?.page
    ? await browserGcodeForHeadlessComparison(options.page, browser, reference)
    : browser;
  expect(comparable).toBe(reference);
}

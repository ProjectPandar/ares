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
import { cstyle, setConfigLine, withGuiProjectOptions, withSelectedPresets } from "./selectedPresetLines";

const root = fileURLToPath(new URL("../../", import.meta.url));
const CONFIG = "Metadata/project_settings.config";

export async function expectNative(capture: string, saved: string, directory: string) {
  const selection = nativeSelection(process.env.ARES_ORCA_PRESET_SELECT_BIN!, `${directory}selection/`, saved, ["BBL"]);
  const full = JSON.parse(selection.full_fff_config) as Record<string, unknown>;
  const configured = unzipSync(readFileSync(saved))[CONFIG]!;
  const savedConfig = JSON.parse(strFromU8(configured)) as Record<string, unknown>;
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
  const reference = withoutCliGroups(lines.join("\n"), {
    ...selection,
    full_fff_config: JSON.stringify({
      ...full,
      ...(differences ? { different_settings_to_system: differences } : {}),
    }),
  });
  expect(normalize(readFileSync(capture, "utf8"), "Ares")).toBe(reference);
}

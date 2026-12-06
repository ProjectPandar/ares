import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
/** H2D, two Bambu PLA Basic, one cube on one plate. */
const SOURCE = `${repositoryRoot}tests/parity/type1-nozzle-change-markers/cross-head.3mf`;
const PROJECT_SETTINGS = "Metadata/project_settings.config";

/**
 * The source project with one process and one printer setting changed from their system presets, and
 * `records` deciding whether the project also carries the save's own record of them. A saved project
 * records what each slot changed in one column of `different_settings_to_system` — the process, one per
 * filament, then the printer — and opening it replaces every key a column does not list with that slot's
 * system preset value (`Preset::load_external_config`, `src/libslic3r/Preset.cpp:1090-1118`, replacing at
 * `:1113`; the column's key set comes from `PresetBundle::project_different_keys`,
 * `src/libslic3r/PresetBundle.cpp:5525-5531`).
 *
 * `prime_tower_skip_points` is 0 so the tower return takes its defined route rather than the unset-X
 * Type 1 return whose result is not defined (`src/libslic3r/GCode.cpp:1513-1538`).
 */
export function sessionRefreshProject(path: string, records: "recorded" | "unrecorded") {
  const entries = unzipSync(readFileSync(SOURCE));
  const config = JSON.parse(strFromU8(entries[PROJECT_SETTINGS])) as Record<string, unknown>;
  const columns = Array.from({ length: (config.filament_settings_id as string[]).length + 2 }, () => "");
  if (records === "recorded") {
    columns[0] = "prime_tower_skip_points";
    columns[columns.length - 1] = "printer_notes";
  }
  entries[PROJECT_SETTINGS] = strToU8(
    JSON.stringify({
      ...config,
      prime_tower_skip_points: "0",
      printer_notes: "A session preset refresh fixture.",
      different_settings_to_system: columns,
    }),
  );
  writeFileSync(path, zipSync(entries));
  return path;
}

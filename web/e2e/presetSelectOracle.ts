import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { basename } from "node:path";
import { fileURLToPath } from "node:url";
import { strFromU8, unzipSync } from "fflate";
import { oraclePath } from "./oracleEnv";
import { windowNozzleTypes } from "./orcaGcode";
import { nativeConfigDef } from "./settingsOracle";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const orca = process.env.ORCA_SLICER_DIR ?? `${repositoryRoot}OrcaSlicer/`;
export const PROJECT_CONFIG = "Metadata/project_settings.config";

export interface NativePreset {
  name: string;
  config: Record<string, { serialized: string }>;
}

/** One `PresetCollection` after the load: its selected preset and the edited copy the plater slices. */
export interface NativeCollection {
  selected: NativePreset;
  edited: NativePreset;
  dirty: boolean;
}

export interface NativeSelection {
  process: NativeCollection;
  printer: NativeCollection;
  filament: NativeCollection;
  filament_presets: string[];
  project_config: Record<string, { serialized: string }>;
  /**
   * The project config the plater slices and saves: full_fff_config(false) as save_to_json writes it, with the
   * nozzle volume types of the window.
   */
  full_fff_config: string;
}

/** The plater session after the project opens, as the probe replays it. */
export interface SessionSteps {
  wizard?: Record<string, Record<string, string[]>>;
  select?: { printer?: string; process?: string; filaments?: string[] };
  /** Process options the sidebar edits, serialized. */
  process_edit?: Record<string, string>;
  filament_slot_edits?: [{ append: string }, { remove_last: true }];
  sync_nozzle_diameter?: string;
}

/** The preset-select probe, or null where CI does not provision it. */
export const presetSelectProbe = () =>
  oraclePath(
    "ARES_ORCA_PRESET_SELECT_BIN",
    "the preset-select probe",
    "tools/chain-probe/preset-select.patch built at 40ecc66f7",
  );

/**
 * The project config as ConfigBase::load_from_json reads its JSON arrays (Config.cpp:1032-1052): ConfigOptionStrings
 * quoted and `;`-joined, ConfigOptionPointsGroups `#`-joined, other vectors `,`-joined.
 */
function serialized(config: Record<string, string | string[]>) {
  const defs = nativeConfigDef(repositoryRoot);
  const unknown: string[] = [];
  const options: Record<string, string> = {};
  for (const [key, value] of Object.entries(config)) {
    const def = defs.get(key);
    if (!def) unknown.push(key);
    else if (typeof value === "string") options[key] = value;
    else if (def.type === "strings") options[key] = value.map((item) => JSON.stringify(item)).join(";");
    else options[key] = value.join(def.type === "points_groups" ? "#" : ",");
  }
  return { options, unknown };
}

/** `Preset::get_default_bed_type` (Preset.cpp:1120-1154); the shipped presets hold names, "4" or nothing. */
const defaultBedType = (value: string) => (value === "4" ? "Textured PEI Plate" : value || "High Temp Plate");

/**
 * `config`, a project config, with what the window's sidebar gives its printer: a type for every nozzle, and the
 * default plate type of a printer without the plate type box (Plater.cpp:3879-3912). Only Bambu Lab printers of an
 * installed vendor (`bbl`) and printers with several plate types have that box.
 */
export function withSidebarValues(
  config: Record<string, string | string[]>,
  bbl = false,
): Record<string, string | string[]> {
  const values = {
    ...config,
    nozzle_volume_type: windowNozzleTypes(config.nozzle_diameter as string[], config.nozzle_volume_type as string[]),
  };
  if (bbl || config.support_multi_bed_types === "1") return values;
  return { ...values, curr_bed_type: defaultBedType((config.default_bed_type as string | undefined) ?? "") };
}

/**
 * PresetBundle::load_config_model (PresetBundle.hpp:590-591) as Plater.cpp:9622 calls it when the plater
 * opens the 3MF `project`, and sync_loaded_project_filament_config after it (Plater.cpp:9755), run by the
 * preset-select probe in `directory`. The system presets are those of `vendors` and of the two bundles the GUI
 * always installs, Custom and OrcaFilamentLibrary (PresetUpdater.cpp:1063-1067). `steps` follow the load: the
 * GuideFrame wizard confirmed with `wizard` checked ({vendor: {model: [variant]}}), the sidebar picks `select`, then
 * the sidebar process edits `process_edit`.
 */
export function nativeSelection(
  probe: string,
  directory: string,
  project: string,
  vendors: string[],
  steps: SessionSteps = {},
): NativeSelection {
  rmSync(directory, { recursive: true, force: true });
  const system = `${directory}data/system/`;
  mkdirSync(system, { recursive: true });
  for (const vendor of ["Custom", "OrcaFilamentLibrary", ...vendors]) {
    symlinkSync(`${orca}resources/profiles/${vendor}.json`, `${system}${vendor}.json`);
    symlinkSync(`${orca}resources/profiles/${vendor}`, `${system}${vendor}`);
  }
  const entries = unzipSync(readFileSync(project));
  // bbs_3mf.cpp:1539-1551: the OrcaSlicer metadata tag is the file version, else the Application's.
  const model = strFromU8(entries["3D/3dmodel.model"]);
  const version = (/<metadata name="OrcaSlicer">([^<]+)/.exec(model) ??
    /<metadata name="Application">[^<]*-([^<-]+)/.exec(model))![1];
  const { options, unknown } = serialized(JSON.parse(strFromU8(entries[PROJECT_CONFIG])));
  writeFileSync(`${directory}unknown-keys.json`, JSON.stringify(unknown));
  const request = {
    data_directory: `${directory}data`,
    // The browser models the GUI app, whose printer tab seeds extruder_nozzle_stats on every printer load
    // (TabPrinter::on_preset_loaded, Tab.cpp:6512-6520).
    printer_tab: true,
    // The wizard installs a vendor bundle from the resources (PresetBundle.cpp:1979-1984).
    ...(steps.wizard ? { resources_directory: `${orca}resources` } : {}),
    projects: [{ filename: basename(project), version, options, ...steps }],
    output: `${directory}native.json`,
  };
  writeFileSync(`${directory}request.json`, JSON.stringify(request, null, 2));
  execFileSync(probe, {
    cwd: directory,
    env: { ...process.env, ARES_PRESET_SELECT_REQUEST: `${directory}request.json` },
    stdio: ["ignore", "pipe", "pipe"],
  });
  const replay = JSON.parse(readFileSync(`${directory}native.json`, "utf8")).projects[0];
  if (steps.filament_slot_edits && replay.filament_slot_edits_applied !== steps.filament_slot_edits.length) {
    throw new Error("The OrcaSlicer preset-select probe did not apply the requested filament slot edits");
  }
  const config = JSON.parse(replay.result.full_fff_config);
  // Plater.cpp:1526-1535, PresetBundle.cpp:6145: the window sidebar writes its two empty AMS tables.
  config.extruder_ams_count = ["1#0|4#0", "1#0|4#0"];
  const bbl = vendors.includes("BBL") && config.printer_model.startsWith("Bambu Lab");
  return { ...replay.result, full_fff_config: JSON.stringify(withSidebarValues(config, bbl)) };
}

/**
 * The GuideFrame "All LH models" check: every LH model with each nozzle variant, the model's `nozzle_diameter`
 * entries (PresetBundle.cpp:8319-8327).
 */
export function lhModels() {
  const profiles = `${orca}resources/profiles/`;
  const vendor = JSON.parse(readFileSync(`${profiles}LH.json`, "utf8")) as {
    machine_model_list: { name: string; sub_path: string }[];
  };
  return Object.fromEntries(
    vendor.machine_model_list.map(({ name, sub_path }) => [
      name,
      (
        JSON.parse(readFileSync(`${profiles}LH/${sub_path}`, "utf8")) as { nozzle_diameter: string }
      ).nozzle_diameter.split(";"),
    ]),
  );
}

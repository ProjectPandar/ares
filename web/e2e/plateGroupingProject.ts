import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
/** H2D, two Bambu PLA Basic, one cube; filament 2 prints the top surfaces (`top_surface_filament_id` 2). */
const SOURCE = `${repositoryRoot}tests/parity/type1-nozzle-change-markers/cross-head.3mf`;
const MODEL = "3D/3dmodel.model";
const MODEL_SETTINGS = "Metadata/model_settings.config";
const PROJECT_SETTINGS = "Metadata/project_settings.config";
const SEQUENCE = "Metadata/filament_sequence.json";
/** The H2D's 350 mm plate plus the gap between plates (`LOGICAL_PART_PLATE_GAP`, a fifth of the width). */
const PLATE_STRIDE = 420;

const once = (text: string, pattern: RegExp, what: string) => {
  const match = pattern.exec(text);
  if (!match) throw new Error(`${SOURCE}: no ${what}`);
  return match[0];
};

/**
 * The source project with a second cube on a second plate, as "Add plate" and a move leave it, and the global
 * grouping at its default, Auto For Flush. Both plates keep the Auto For Flush a new plate gets
 * (`PartPlate.cpp:264`). `plate1` replaces plate 1's own `filament_map_mode` entry.
 */
export function plateGroupingProject(path: string, plate1?: string) {
  const entries = unzipSync(readFileSync(SOURCE));
  const text = (name: string) => strFromU8(entries[name]);

  let model = text(MODEL);
  const object = once(model, /^ *<object id="2"[\s\S]*?<\/object>\n/m, "object 2");
  model = model.replace(
    object,
    object + object.replace('id="2"', 'id="3"').replace('"00000001-', '"00000003-').replace('"00010000-', '"00030000-'),
  );
  const item = once(model, /^ *<item objectid="2"[^\n]*\n/m, "build item of object 2");
  const moved = item
    .replace('objectid="2"', 'objectid="3"')
    .replace('"00000002-', '"00000004-')
    .replace(
      / (\d+(?:\.\d+)?) (\d+(?:\.\d+)?) (\d+(?:\.\d+)?)"/,
      (_, x, y, z) => ` ${Number(x) + PLATE_STRIDE} ${y} ${z}"`,
    );
  if (moved === item) throw new Error(`${SOURCE}: the build item has no translation`);
  entries[MODEL] = strToU8(model.replace(item, item + moved));

  let settings = text(MODEL_SETTINGS);
  const settingsObject = once(settings, /^ *<object id="2"[\s\S]*?<\/object>\n/m, "object 2 settings");
  settings = settings.replace(settingsObject, settingsObject + settingsObject.replace('id="2"', 'id="3"'));
  const plate = once(settings, /^ *<plate>[\s\S]*?<\/plate>\n/m, "plate 1");
  const second = plate
    .replace('key="plater_id" value="1"', 'key="plater_id" value="2"')
    .replace('key="object_id" value="2"', 'key="object_id" value="3"')
    .replace(/key="identify_id" value="(\d+)"/, (_, id) => `key="identify_id" value="${Number(id) + 1}"`);
  const mode = '    <metadata key="filament_map_mode" value="Auto For Flush"/>\n';
  if (!plate.includes(mode)) throw new Error(`${SOURCE}: plate 1 is not Auto For Flush`);
  entries[MODEL_SETTINGS] = strToU8(
    settings.replace(plate, (plate1 === undefined ? plate : plate.replace(mode, plate1)) + second),
  );

  const config = JSON.parse(text(PROJECT_SETTINGS)) as Record<string, unknown>;
  // The source's cross-head script omits X, so Native would move from an unset position (GCode.cpp:1521-1538).
  const script = String(config.change_filament_gcode).replace(/\n+$/, "");
  entries[PROJECT_SETTINGS] = strToU8(
    JSON.stringify({
      ...config,
      change_filament_gcode: `${script}\nG1 X80 Y265 F18000\n`,
      filament_map_mode: "Auto For Flush",
    }),
  );
  const sequence = JSON.parse(text(SEQUENCE)) as Record<string, unknown>;
  entries[SEQUENCE] = strToU8(JSON.stringify({ ...sequence, plate_2: sequence.plate_1 }));

  writeFileSync(path, zipSync(entries));
  return path;
}

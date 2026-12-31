import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
/** Snapmaker J1, two Snapmaker J1 PLA (red, blue); coral.stl (object 2) prints with filament 1, azure.stl (object 4) with 2. */
export const SOURCE = `${repositoryRoot}tests/parity/type2-tower-entry-z/j1-two-tools.3mf`;
const MODEL = "3D/3dmodel.model";
const MODEL_SETTINGS = "Metadata/model_settings.config";
/** The J1's 324 mm plate plus the gap between plates (`LOGICAL_PART_PLATE_GAP`, a fifth of the width). */
const PLATE_STRIDE = 324 + 324 / 5;

const once = (text: string, pattern: RegExp, what: string) => {
  const match = pattern.exec(text);
  if (!match) throw new Error(`${SOURCE}: no ${what}`);
  return match[0];
};

/**
 * The source project with azure.stl moved to a second plate and set to filament 1, as a move to a new plate and
 * Change Filament leave it. Each plate prints with filament 1 alone, so a filament change can be added on either.
 */
export function layerTicksProject(path: string) {
  const entries = unzipSync(readFileSync(SOURCE));
  const text = (name: string) => strFromU8(entries[name]);
  const model = text(MODEL);
  const item = once(model, /<item objectid="4"[^>]*\/>/, "build item of object 4");
  const moved = item.replace(/ 143 92 0"/, ` ${143 + PLATE_STRIDE} 92 0"`);
  if (moved === item) throw new Error(`${SOURCE}: object 4 is not at 143 92 0`);
  entries[MODEL] = strToU8(model.replace(item, moved));

  let settings = text(MODEL_SETTINGS);
  const azure = once(settings, /<object id="4"[\s\S]*?<\/object>/, "object 4 settings");
  settings = settings.replace(
    azure,
    azure.replace('<metadata key="extruder" value="2" />', '<metadata key="extruder" value="1" />'),
  );
  const instance = once(
    settings,
    /\s*<model_instance>\s*<metadata key="object_id" value="4" \/>[\s\S]*?<\/model_instance>/,
    "plate instance of object 4",
  );
  const plate1 = once(settings, /<plate>[\s\S]*?<\/plate>/, "plate 1");
  const plate2 = plate1
    .replace('<metadata key="plater_id" value="1" />', '<metadata key="plater_id" value="2" />')
    .replace(/\s*<model_instance>[\s\S]*<\/model_instance>/, instance);
  settings = settings.replace(plate1, `${plate1.replace(instance, "")}\n  ${plate2}`);
  if (settings.includes('<metadata key="extruder" value="2" />'))
    throw new Error(`${SOURCE}: object 4 keeps filament 2`);
  entries[MODEL_SETTINGS] = strToU8(settings);
  writeFileSync(path, zipSync(entries));
  return path;
}

/** The members that hold the objects' heights, 7.2 and 4.8 mm around their centre. */
const HEIGHT_MEMBERS = [MODEL, MODEL_SETTINGS, "3D/Objects/coral.stl_1.model", "3D/Objects/azure.stl_2.model"];

/**
 * The J1 source project with distinctive machine pause and template scripts, for the
 * PausePrint and Template G-code block tests.
 *
 * Its objects are 7.25 and 4.75 mm high, which is exact in binary. Opening a project drops its objects onto the
 * plate (Plater.cpp:10019), the command line leaves them as saved: from the source's 3.5999999 the two differ by
 * 4.6e-9 mm, layer 3 lies at 0.6799999999999999 or 0.68, and that decides about a lift at a filament change.
 */
export function layerTickGcodesProject(path: string) {
  const entries = unzipSync(readFileSync(SOURCE));
  for (const member of HEIGHT_MEMBERS)
    entries[member] = strToU8(
      strFromU8(entries[member])
        .replace(/3\.5999999\d*/g, "3.625")
        .replace(/2\.400000\d+/g, "2.375"),
    );
  const config = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  config.machine_pause_gcode = "M117 PAUSE_TICK";
  config.template_custom_gcode = "M117 TEMPLATE_TICK";
  // A GUI edit of the printer lists its keys in the machine slot (the last entry).
  const differences = config.different_settings_to_system as string[];
  differences[differences.length - 1] = "machine_pause_gcode;template_custom_gcode";
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(config));
  writeFileSync(path, zipSync(entries));
  return path;
}

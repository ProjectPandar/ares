import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
/**
 * X2D, three Bambu PLA Basic, three objects printed by filaments 1, 2 and 3. Its plate holds a first-layer
 * sequence "1 2 3" and one other-layers range, layers 2-6 in the order 1 2 3, which the project config mirrors.
 */
const SOURCE = `${repositoryRoot}tests/parity/filament-group-flush-mechanisms/x2d_pla_other_layers_ascending_custom_order.3mf`;
const MODEL = "3D/3dmodel.model";
const MODEL_SETTINGS = "Metadata/model_settings.config";
const PROJECT_SETTINGS = "Metadata/project_settings.config";
const SEQUENCE = "Metadata/filament_sequence.json";
/** The X2D's 256 mm plate plus the gap between plates (`LOGICAL_PART_PLATE_GAP`, a fifth of the width). */
const PLATE_STRIDE = 256 + 256 / 5;

const once = (text: string, pattern: RegExp, what: string) => {
  const match = pattern.exec(text);
  if (!match) throw new Error(`${SOURCE}: no ${what}`);
  return match[0];
};

export interface PlateSequenceOptions {
  /** Replaces plate 1's sequence entries; `""` leaves the plate with none (Auto). */
  plate1?: string;
  /** Makes filament 3 a mixed filament of filaments 1 and 2. */
  mixed?: boolean;
  /** Keeps this `thumbnails` value as a change to the machine preset. */
  thumbnails?: string;
}

/**
 * The source project with a copy of the filament 1 object on a second plate, as "Add plate" and a move leave it.
 * Only plate 1 holds a sequence of its own: the project config keeps the defaults, so a plate without its own
 * sequence is Auto, as a project the GUI saves (`Plater.cpp:23229-23236` writes the plate's config only).
 */
export function plateSequenceProject(path: string, { plate1, mixed = false, thumbnails }: PlateSequenceOptions = {}) {
  const entries = unzipSync(readFileSync(SOURCE));
  const text = (name: string) => strFromU8(entries[name]);

  let model = text(MODEL);
  const object = once(model, /<object id="2"[\s\S]*?<\/object>\s*/, "object 2");
  const copy = object
    .replace('id="2"', 'id="5"')
    .replace(/p:UUID="[0-9a-f]{8}-/g, (uuid) => `${uuid.slice(0, -9)}00000005-`);
  const item = once(model, /<item objectid="2"[^>]*\/>/, "build item of object 2");
  const moved = item
    .replace('objectid="2"', 'objectid="5"')
    .replace(/p:UUID="[0-9a-f]{8}-/, 'p:UUID="00000006-')
    .replace(
      / (\d+(?:\.\d+)?) (\d+(?:\.\d+)?) (\d+(?:\.\d+)?)"/,
      (_, x, y, z) => ` ${Number(x) + PLATE_STRIDE} ${y} ${z}"`,
    );
  if (moved === item) throw new Error(`${SOURCE}: the build item has no translation`);
  // The copy is the last object, as a new object is.
  entries[MODEL] = strToU8(
    model.replace("</resources>", `${copy}</resources>`).replace("</build>", `${moved}\n </build>`),
  );

  let settings = text(MODEL_SETTINGS);
  const settingsObject = once(settings, /<object id="2"[\s\S]*?<\/object>\s*/, "object 2 settings");
  const lastObject = once(settings, /<object id="4"[\s\S]*?<\/object>\s*/, "object 4 settings");
  settings = settings.replace(lastObject, lastObject + settingsObject.replace('id="2"', 'id="5"'));
  const assembled = once(settings, /<assemble_item object_id="2"[^>]*\/>/, "assemble item of object 2");
  const assembledCopy = assembled
    .replace('object_id="2"', 'object_id="5"')
    .replace(
      / (\d+(?:\.\d+)?) (\d+(?:\.\d+)?) (\d+(?:\.\d+)?)"/,
      (_, x, y, z) => ` ${Number(x) + PLATE_STRIDE} ${y} ${z}"`,
    );
  settings = settings.replace("</assemble>", `${assembledCopy}\n  </assemble>`);
  const plate = once(settings, /<plate>[\s\S]*?<\/plate>\s*/, "plate 1");
  const sequence = once(plate, /<metadata key="first_layer_print_sequence"[\s\S]*?(?=<\/plate>)/, "plate 1 sequence");
  const second = plate
    .replace(sequence, "")
    .replace(/<model_instance>[\s\S]*<\/model_instance>\s*/, (instances) => {
      const first = once(instances, /<model_instance>[\s\S]*?<\/model_instance>\s*/, "plate 1 instance");
      return first
        .replace('key="object_id" value="2"', 'key="object_id" value="5"')
        .replace(/key="identify_id" value="(\d+)"/, (_, id) => `key="identify_id" value="${Number(id) + 3}"`);
    })
    .replace('key="plater_id" value="1"', 'key="plater_id" value="2"')
    .replace(/<metadata key="(thumbnail_file|thumbnail_no_light_file|top_file|pick_file)"[^>]*\/>\s*/g, "");
  const first = plate1 === undefined ? plate : plate.replace(sequence, plate1);
  entries[MODEL_SETTINGS] = strToU8(settings.replace(plate, first + second));

  const project = JSON.parse(text(PROJECT_SETTINGS)) as Record<string, unknown>;
  // The tower return takes its defined route: with the skip points on, the Type 1 return reads an unset
  // X (GCode.cpp:1521-1538), whose result is not defined, and the stock macro and the live tower stay.
  project.prime_tower_skip_points = "0";
  // `Preset.cpp:1627`: the printer note is a machine setting that nothing renders and that only echoes
  // into the config block, so it records a change to the machine preset without changing a slice.
  project.printer_notes = "A plate filament sequence fixture.";
  // `PresetBundle.cpp:5586-5595`: a project the GUI saves records every setting the user changed from its system
  // preset in `different_settings_to_system`, one entry per preset slot — the process, then each filament, then
  // the machine. A load refreshes the settings a slot's own entry does not list back to that slot's system preset,
  // and only when that entry is non-empty (`Preset::load_external_config`, `Preset.cpp:1090-1118`, refreshing at
  // `:1107-1114` over `PresetBundle::project_different_keys`, reached per slot from `PresetBundle.cpp:6314-6328`),
  // so the skip points above reach the slice only once they are recorded, as the user's own change to the process
  // preset. The machine slot records the printer note above, which makes that slot's entry non-empty too, so the
  // load refreshes every printer setting the slot does not list and the comparison asserts the same bytes whether
  // the refresh is read per slot or, as the command line reads it, for every slot at once
  // (`OrcaSlicer.cpp:2775-2779`, applied in the write-back at `:3190`). The other settings here need no entry: the
  // print sequences belong to no preset collection, and the plate carries its own in `model_settings.config`
  // above, while the mixed filament keys are project options (`PresetBundle.cpp:160-167`), which a load applies
  // from the project.
  project.different_settings_to_system = [
    "prime_tower_skip_points",
    ...Array.from({ length: (project.filament_colour as string[]).length }, () => ""),
    thumbnails ? "printer_notes;thumbnails" : "printer_notes",
  ];
  if (thumbnails) project.thumbnails = thumbnails;
  project.first_layer_print_sequence = ["0"];
  project.other_layers_print_sequence = ["0"];
  project.other_layers_print_sequence_nums = "0";
  if (mixed) {
    project.filament_is_mixed = ["0", "0", "1"];
    project.filament_mixed_components = ["", "", "1,2"];
    project.filament_mixed_sublayer_ratios = ["", "", "1,1"];
  }
  entries[PROJECT_SETTINGS] = strToU8(JSON.stringify(project));

  const plates = JSON.parse(text(SEQUENCE)) as Record<string, unknown>;
  entries[SEQUENCE] = strToU8(JSON.stringify({ ...plates, plate_2: plates.plate_1 }));
  writeFileSync(path, zipSync(entries));
  return path;
}

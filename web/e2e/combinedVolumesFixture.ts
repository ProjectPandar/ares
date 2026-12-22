import { readFileSync } from "node:fs";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";

const BASE = "saved-nonordinary-volumes/modifier.3mf";
const MODIFIER = "saved-precise-seam-volumes/dormant.3mf";
const NEGATIVE = "saved-nonordinary-volumes/negative.3mf";
const ENFORCER = "saved-nonordinary-volumes/enforcer.3mf";
const BLOCKER = "saved-nonordinary-volumes/blocker.3mf";

const PRECISE =
  '      <metadata key="precise_seam_config:wall_loops" value="03"/>\n' +
  '      <metadata key="precise_seam_config:bridge_flow" value="1.00"/>\n' +
  '      <metadata key="precise_seam_config:sparse_infill_density" value="20.0%"/>\n' +
  '      <metadata key="precise_seam_config:enable_overhang_speed" value="1,0"/>\n';

const CANONICAL =
  '      <metadata key="wall_loops" value="03"/>\n' +
  '      <metadata key="bridge_flow" value="1.00"/>\n' +
  '      <metadata key="sparse_infill_density" value="20.0%"/>\n' +
  '      <metadata key="infill_wall_overlap" value="15.00%"/>\n' +
  '      <metadata key="bridge_line_width" value="100.0%"/>\n' +
  '      <metadata key="print_extruder_id" value="01,002"/>\n' +
  '      <metadata key="bridge_speed" value="25.0"/>\n' +
  '      <metadata key="internal_bridge_speed" value="150.0%"/>\n' +
  '      <metadata key="top_shell_layers" value="04"/>\n' +
  '      <metadata key="fuzzy_skin_thickness" value="0.20"/>\n' +
  '      <metadata key="enable_overhang_speed" value="1,0"/>\n' +
  '      <metadata key="seam_gap" value="10.0%"/>\n' +
  '      <metadata key="extruder" value="1"/>\n';

const RELS =
  '<?xml version="1.0" encoding="UTF-8"?>\n' +
  '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">\n' +
  ' <Relationship Target="/3D/Objects/base-box.stl_1.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>\n' +
  ' <Relationship Target="/3D/Objects/modifier.model" Id="rel-2" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>\n' +
  ' <Relationship Target="/3D/Objects/negative.model" Id="rel-3" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>\n' +
  ' <Relationship Target="/3D/Objects/enforcer.model" Id="rel-4" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>\n' +
  ' <Relationship Target="/3D/Objects/blocker.model" Id="rel-5" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>\n' +
  "</Relationships>";

const MODEL =
  '<?xml version="1.0" encoding="UTF-8"?>\n' +
  '<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:BambuStudio="http://schemas.bambulab.com/package/2021" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06" requiredextensions="p">\n' +
  ' <metadata name="Application">BambuStudio-02.06.00.51</metadata>\n' +
  ' <metadata name="OrcaSlicer">2.4.2</metadata>\n' +
  ' <metadata name="BambuStudio:3mfVersion">1</metadata>\n' +
  " <resources>\n" +
  '  <object id="2" p:UUID="00000001-61cb-4c03-9d28-80fed5dfa1dc" type="model">\n' +
  "   <components>\n" +
  '    <component p:path="/3D/Objects/base-box.stl_1.model" objectid="1" p:UUID="00010000-b206-40ff-9872-83e8017abed1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>\n' +
  '    <component p:path="/3D/Objects/modifier.model" objectid="2" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>\n' +
  '    <component p:path="/3D/Objects/negative.model" objectid="3" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>\n' +
  '    <component p:path="/3D/Objects/enforcer.model" objectid="4" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>\n' +
  '    <component p:path="/3D/Objects/blocker.model" objectid="5" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>\n' +
  "   </components>\n" +
  "  </object>\n" +
  " </resources>\n" +
  ' <build p:UUID="2c7c17d8-22b5-4d84-8835-1976022ea369">\n' +
  '  <item objectid="2" p:UUID="00000002-b1ec-4553-aec9-835e5b724bb4" transform="1 0 0 0 1 0 0 0 1 110 110 0" printable="1" auto_drop="1"/>\n' +
  " </build>\n" +
  "</model>\n";

const metadata = (key: string, value: string) => `      <metadata key="${key}" value="${value}"/>\n`;

function part(
  id: number,
  subtype: string,
  name: string,
  source: string,
  extra: string,
  seam: string | undefined,
  sourceVolume: number,
) {
  let out = `    <part id="${id}" subtype="${subtype}">\n`;
  if (seam !== undefined) out += metadata("precise_seam_type", seam);
  out += metadata("name", name);
  out += metadata("matrix", "1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1");
  out += metadata("source_file", source);
  out += metadata("source_object_id", "0");
  out += metadata("source_volume_id", String(sourceVolume));
  out += metadata("source_offset_x", "0");
  out += metadata("source_offset_y", "0");
  out += metadata("source_offset_z", "0");
  out += extra;
  out +=
    '      <mesh_stat edges_fixed="0" degenerate_facets="0" facets_removed="0" facets_reversed="0" backwards_edges="0"/>\n    </part>\n';
  return out;
}

function modelSettings() {
  let out =
    '<?xml version="1.0" encoding="UTF-8"?>\n<config>\n  <object id="2">\n    <metadata key="name" value="combined-volumes"/>\n    <metadata key="extruder" value="1"/>\n';
  out += part(1, "normal_part", "base-box.stl", "base-box.stl", "", undefined, 0);
  out += part(2, "modifier_part", "modifier", "modifier.model", PRECISE, "precise_seam_left", 1);
  out += part(3, "negative_part", "negative", "negative.model", CANONICAL, undefined, 2);
  out += part(4, "support_enforcer", "enforcer", "enforcer.model", "", undefined, 3);
  out += part(5, "support_blocker", "blocker", "blocker.model", "", undefined, 4);
  out +=
    '  </object>\n  <plate>\n    <metadata key="plater_id" value="1"/>\n    <metadata key="plater_name" value=""/>\n    <metadata key="locked" value="false"/>\n    <metadata key="filament_map_mode" value="Auto For Flush"/>\n    <metadata key="gcode_file" value=""/>\n    <model_instance>\n      <metadata key="object_id" value="2"/>\n      <metadata key="instance_id" value="0"/>\n      <metadata key="identify_id" value="45"/>\n    </model_instance>\n  </plate>\n  <assemble>\n  </assemble>\n</config>\n';
  return out;
}

function archive(path: string): Record<string, Uint8Array> {
  return unzipSync(readFileSync(new URL(`../../tests/parity/${path}`, import.meta.url)));
}

function model(path: string, member: string) {
  return strFromU8(archive(path)[member]);
}

function retag(xml: string, oldId: number, id: number) {
  const needle = `<object id="${oldId}"`;
  if (!xml.includes(needle)) throw new Error(`missing ${needle}`);
  return xml.replace(needle, `<object id="${id}"`);
}

function painted(xml: string) {
  const start = xml.indexOf("<triangle ");
  const end = start < 0 ? -1 : xml.indexOf("/>", start);
  if (end < 0) throw new Error("fixture mesh has no closed triangle");
  return `${xml.slice(0, end)} paint_supports="4" paint_seam="8" paint_color="8" paint_fuzzy_skin="4"${xml.slice(end)}`;
}

/**
 * One object with all five volume types, per-volume config keys (including a precise-seam modifier with prefixed
 * dormant keys and a negative volume with non-canonical spellings), and one triangle painted with support, seam,
 * colour and fuzzy-skin facets in every volume mesh.
 */
export function combinedVolumesFixture(): Buffer {
  const base = archive(BASE);
  const baseBox = strFromU8(base["3D/Objects/base-box.stl_1.model"]);
  const entries: Record<string, Uint8Array> = { ...base };
  for (const name of Object.keys(entries)) {
    if (
      name.startsWith("3D/Objects/") ||
      name === "3D/3dmodel.model" ||
      name === "3D/_rels/3dmodel.model.rels" ||
      name === "Metadata/model_settings.config"
    ) {
      delete entries[name];
    }
  }
  for (const [name, xml] of [
    ["3D/Objects/base-box.stl_1.model", baseBox],
    ["3D/Objects/modifier.model", retag(model(MODIFIER, "3D/Objects/modifier.model"), 3, 2)],
    ["3D/Objects/negative.model", retag(model(NEGATIVE, "3D/Objects/negative.model"), 3, 3)],
    ["3D/Objects/enforcer.model", retag(model(ENFORCER, "3D/Objects/enforcer.model"), 3, 4)],
    ["3D/Objects/blocker.model", retag(model(BLOCKER, "3D/Objects/blocker.model"), 3, 5)],
  ] as const) {
    entries[name] = strToU8(painted(xml));
  }
  entries["3D/_rels/3dmodel.model.rels"] = strToU8(RELS);
  entries["3D/3dmodel.model"] = strToU8(MODEL);
  entries["Metadata/model_settings.config"] = strToU8(modelSettings());
  return Buffer.from(zipSync(entries));
}

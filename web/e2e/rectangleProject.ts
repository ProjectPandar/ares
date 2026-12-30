import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";

const base = fileURLToPath(
  new URL("../../tests/parity/by-object-filament-header/mixed-parts-by-object-tower.3mf", import.meta.url),
);

function uuid(hex: string) {
  return `00000000-0000-0000-0000-${hex.padStart(12, "0")}`;
}

function meshObject(source: string, id: number, scale = 1) {
  let block = source.replace('id="11"', `id="${id}"`).replace(/p:UUID="[^"]*"/, `p:UUID="${uuid(id.toString(16))}"`);
  if (scale !== 1) {
    block = block.replace(
      /<vertex x="(-?\d+(?:\.\d+)?)" y="(-?\d+(?:\.\d+)?)" z="(-?\d+(?:\.\d+)?)" \/>/g,
      (_all, x: string, y: string, z: string) =>
        `<vertex x="${Number(x) * scale}" y="${Number(y) * scale}" z="${Number(z) * scale}" />`,
    );
  }
  return block;
}

function assembly(id: number, parts: [number, number], vertical: boolean) {
  const y = vertical ? [-7, 7] : [0, 0];
  const x = vertical ? [0, 0] : [-7, 7];
  const z = vertical ? [1.5, 3.0] : [1.5, 3.0];
  const sz = [0.3, 0.6];
  return (
    `<object id="${id}" type="model" p:UUID="${uuid(id.toString(16))}"><components>` +
    parts
      .map(
        (part, index) =>
          `<component objectid="${part}" transform="1.0 0 0 0 1.0 0 0 0 ${sz[index]} ${x[index]} ${y[index]} ${z[index]}" p:UUID="${uuid((id * 16 + index).toString(16))}" />`,
      )
      .join("") +
    "</components></object>"
  );
}

function item(objectId: number, transform: string, identify: number) {
  return `<item objectid="${objectId}" p:UUID="${uuid((identify + 1000).toString(16))}" transform="${transform}" printable="1" auto_drop="1" />`;
}

function config() {
  const object = (id: number, name: string, parts: [number, string][]) =>
    `<object id="${id}"><metadata key="name" value="${name}" /><metadata key="extruder" value="1" />` +
    parts
      .map(
        ([part, partName]) =>
          `<part id="${part}" subtype="normal_part"><metadata key="name" value="${partName}" /><metadata key="extruder" value="1" /></part>`,
      )
      .join("") +
    "</object>";
  const instances = [
    [10, 0],
    [20, 0],
    [31, 0],
    [31, 1],
    [41, 0],
    [51, 0],
    [61, 0],
  ] as const;
  return `<?xml version="1.0" encoding="UTF-8"?>
<config>
  ${object(10, "A", [
    [11, "A1"],
    [12, "A2"],
  ])}
  ${object(20, "B", [
    [21, "B1"],
    [22, "B2"],
  ])}
  ${object(31, "C", [[31, "C"]])}
  ${object(41, "D", [[41, "D"]])}
  ${object(51, "E", [[51, "E"]])}
  ${object(61, "F", [[61, "F"]])}
  <plate>
    <metadata key="plater_id" value="1" />
    <metadata key="plater_name" value="" />
    <metadata key="locked" value="false" />
    <metadata key="filament_map_mode" value="Auto For Flush" />
    <metadata key="gcode_file" value="" />
    ${instances
      .map(
        ([id, instance], index) =>
          `<model_instance><metadata key="object_id" value="${id}" /><metadata key="instance_id" value="${instance}" /><metadata key="identify_id" value="${100 + index}" /></model_instance>`,
      )
      .join("")}
  </plate>
  <assemble></assemble>
</config>
`;
}

/**
 * TODO 745 proof project: A and B with two parts each (parts along Y), C one part with two
 * copies, D one part, and E/F overlapping (big E encloses small F).
 */
export function rectangleProject(): Uint8Array<ArrayBuffer> {
  const entries = unzipSync(readFileSync(base));
  const model = strFromU8(entries["3D/3dmodel.model"]);
  const source = model.match(/<object id="11"[\s\S]*?<\/object>/)![0];
  const resources =
    [
      meshObject(source, 11),
      meshObject(source, 12),
      meshObject(source, 21),
      meshObject(source, 22),
      meshObject(source, 31),
      meshObject(source, 41),
      meshObject(source, 51, 2),
      meshObject(source, 61, 0.2),
      assembly(10, [11, 12], true),
      assembly(20, [21, 22], true),
    ].join("") + "";
  const build = [
    item(10, "1 0 0 0 1 0 0 0 1 70 128 0", 1),
    item(20, "1 0 0 0 1 0 0 0 1 150 128 0", 2),
    item(31, "1 0 0 0 1 0 0 0 1 70 40 0", 3),
    item(31, "1 0 0 0 1 0 0 0 1 90 40 0", 4),
    item(41, "1 0 0 0 1 0 0 0 1 70 20 0", 5),
    item(51, "1 0 0 0 1 0 0 0 1 200 200 0", 6),
    item(61, "1 0 0 0 1 0 0 0 1 200 200 0", 7),
  ].join("");
  const next = model
    .replace(/<resources>[\s\S]*?<\/resources>/, `<resources>${resources}</resources>`)
    .replace(/<build[\s\S]*?<\/build>/, `<build p:UUID="${uuid("99")}">${build}</build>`);
  entries["3D/3dmodel.model"] = strToU8(next);
  entries["Metadata/model_settings.config"] = strToU8(config());
  return zipSync(entries) as Uint8Array<ArrayBuffer>;
}

/** Flat object-list search paths (`ObjectDataViewModel::assembly_plate_object_name` / `search_object`). */
import type { Scene, SceneObject, ScenePlate } from "@ares-slicer/wasm";
import { type ListRow, rowKey } from "./listSelection";

export type SearchTarget = { kind: "plate"; plate: number } | { kind: "row"; row: ListRow } | { kind: "none" };

export interface ObjectSearchRow {
  key: string;
  path: string;
  plate: number;
  target: SearchTarget;
}

export interface SearchSegment {
  text: string;
  mark: boolean;
}

const onPlate = ({ instances: [first] }: SceneObject, plate: ScenePlate) =>
  plate.instances.some(([id, instance]) => id === first.id[0] && instance === first.id[1]) &&
  !plate.outside?.some(([id, instance]) => id === first.id[0] && instance === first.id[1]);

function objectRows(
  add: (row: ObjectSearchRow) => void,
  path: string,
  plate: number,
  object: SceneObject,
  fallbackName?: string,
) {
  const name = object.name || fallbackName || `Object ${object.id}`;
  add({
    key: rowKey({ kind: "object", object: object.id }),
    path: `${path}:${name}`,
    plate,
    target: { kind: "row", row: { kind: "object", object: object.id } },
  });
  const parts = object.volumes.length > 1 ? object.volumes : [];
  for (const volume of parts) {
    const partName = volume.name || `Part ${volume.id}`;
    add({
      key: rowKey({ kind: "part", object: object.id, volume: volume.id }),
      path: `${path}:${name}:${partName}`,
      plate,
      target: { kind: "row", row: { kind: "part", object: object.id, volume: volume.id } },
    });
  }
  const ranges = object.layerConfigRanges ?? [];
  if (ranges.length > 0) {
    add({ key: `layers:${object.id}`, path: `${path}:${name}:Layers`, plate, target: { kind: "none" } });
    for (const range of ranges) {
      add({
        key: rowKey({ kind: "layer", object: object.id, min: range.minZ, max: range.maxZ }),
        path: `${path}:${name}:Range ${range.minZ.toFixed(2)}-${range.maxZ.toFixed(2)} (mm)`,
        plate,
        target: { kind: "row", row: { kind: "layer", object: object.id, min: range.minZ, max: range.maxZ } },
      });
    }
  }
  if (object.instances.length > 1) {
    add({ key: `instances:${object.id}`, path: `${path}:${name}:Instances`, plate, target: { kind: "none" } });
    for (let instance = 0; instance < object.instances.length; instance += 1) {
      add({
        key: rowKey({ kind: "instance", object: object.id, instance }),
        path: `${path}:${name}:Instances:Instance ${instance + 1}`,
        plate,
        target: { kind: "row", row: { kind: "instance", object: object.id, instance } },
      });
    }
  }
}

export function objectSearchRows(scene: Scene, fileName?: string): ObjectSearchRow[] {
  const rows: ObjectSearchRow[] = [];
  const add = (row: ObjectSearchRow) => rows.push(row);
  for (const [index, plate] of scene.plates.entries()) {
    const plateLabel = `Plate ${plate.id}${plate.name ? ` (${plate.name})` : ""}`;
    add({ key: `plate:${index}`, path: plateLabel, plate: index, target: { kind: "plate", plate: index } });
    for (const object of scene.objects.filter((item) => onPlate(item, plate))) {
      objectRows((row) => add(row), plateLabel, index, object, fileName);
    }
  }
  const outside = scene.objects.filter((item) => !scene.plates.some((plate) => onPlate(item, plate)));
  if (outside.length > 0) {
    add({ key: "outside", path: "Outside", plate: 0, target: { kind: "none" } });
    for (const object of outside) objectRows((row) => add(row), "Outside", 0, object, fileName);
  }
  if (scene.plates.length === 0) {
    for (const object of scene.objects) objectRows((row) => add(row), "", 0, object, fileName);
  }
  return rows.map((row) => ({ ...row, path: row.path.replace(/^:/, "") }));
}

export function markedSegments(path: string, query: string): SearchSegment[] {
  const needle = query.toLowerCase();
  if (!needle) return path ? [{ text: path, mark: false }] : [];
  const lower = path.toLowerCase();
  const segments: SearchSegment[] = [];
  let start = 0;
  for (let at = lower.indexOf(needle); at >= 0; at = lower.indexOf(needle, at + needle.length)) {
    if (at > start) segments.push({ text: path.slice(start, at), mark: false });
    segments.push({ text: path.slice(at, at + needle.length), mark: true });
    start = at + needle.length;
  }
  if (start < path.length) segments.push({ text: path.slice(start), mark: false });
  return segments;
}

export function objectSearchHits(rows: readonly ObjectSearchRow[], query: string) {
  if (!query) return rows.map((row) => ({ row, segments: markedSegments(row.path, "") }));
  const needle = query.toLowerCase();
  return rows
    .filter((row) => row.path.toLowerCase().includes(needle))
    .map((row) => ({ row, segments: markedSegments(row.path, query) }));
}

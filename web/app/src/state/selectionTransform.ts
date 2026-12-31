import type { Scene } from "@ares-slicer/wasm";
import type { FilamentSelection } from "./filamentAssignment";
import { currentSelectionMode, type SelectionMode } from "./selectionMode";

/** A selected volume `(object index, volume index, instance index)` in the original volume order. */
export type SelectionKey = [object: number, volume: number, instance: number];

export type SelectionTransformState = {
  mode: SelectionMode;
  keys: readonly SelectionKey[];
  /** One full instance (all its volumes) in Instance mode: the existing single-instance path. */
  single: boolean;
};

/**
 * Expands the selected object-list/canvas targets into the volume keys of the core
 * `transformSelection` call. Instance mode selects every volume of the touched instances
 * (`Selection::m_list` holds the whole instance); Volume mode selects the touched volumes.
 * Returns null for no selection.
 */
export function selectionTransform(
  scene: Scene | null,
  targets: readonly FilamentSelection[],
): SelectionTransformState | null {
  if (!scene || targets.length === 0) return null;
  const mode = currentSelectionMode();
  const keys = new Map<string, SelectionKey>();
  for (const target of targets) {
    const objectIndex = scene.objects.findIndex(({ id }) => id === target.object);
    if (objectIndex < 0) continue;
    const object = scene.objects[objectIndex];
    const instances = target.instance === undefined ? object.instances.map((_, index) => index) : [target.instance];
    const volumes =
      mode === "instance" || target.volume === undefined
        ? object.volumes.map((_, index) => index)
        : [object.volumes.findIndex(({ id }) => id === target.volume)];
    for (const instance of instances) {
      if (instance < 0 || instance >= object.instances.length) continue;
      for (const volume of volumes) {
        if (volume < 0 || volume >= object.volumes.length) continue;
        keys.set(`${objectIndex}:${volume}:${instance}`, [objectIndex, volume, instance]);
      }
    }
  }
  if (keys.size === 0) return null;
  const sorted = [...keys.values()].sort(
    (left, right) => left[0] - right[0] || left[1] - right[1] || left[2] - right[2],
  );
  const first = sorted[0];
  const sameInstance = sorted.every((key) => key[0] === first[0] && key[2] === first[2]);
  const object = scene.objects[first[0]];
  const single = mode === "instance" && sameInstance && sorted.length === object.volumes.length;
  return { mode, keys: sorted, single };
}

/** The flat `(object, part, instance)` triples the worker binding takes. */
export function flatSelectionKeys(keys: readonly SelectionKey[]): number[] {
  return keys.flatMap((key) => [key[0], key[1], key[2]]);
}

/** `Selection::update_type` (`Selection.cpp:2317-2455`) over the explicit keys. */
export type SelectionKind =
  | "SingleModifier"
  | "MultipleModifier"
  | "SingleVolume"
  | "MultipleVolume"
  | "SingleFullObject"
  | "MultipleFullObject"
  | "SingleFullInstance"
  | "MultipleFullInstance"
  | "Mixed";

const modifier = (scene: Scene, key: SelectionKey) => scene.objects[key[0]].volumes[key[1]].type !== "ModelPart";

function kindOneObject(scene: Scene, objectIndex: number, group: readonly SelectionKey[]): SelectionKind {
  const object = scene.objects[objectIndex];
  const instances = new Set(group.map((key) => key[2]));
  if (object.volumes.length * object.instances.length === group.length) return "SingleFullObject";
  if (instances.size > 1)
    return instances.size * object.volumes.length === group.length ? "MultipleFullInstance" : "Mixed";
  if (object.volumes.length === group.length) return "SingleFullInstance";
  const modifiers = group.filter((key) => modifier(scene, key)).length;
  if (modifiers === 0) return "MultipleVolume";
  return modifiers === group.length ? "MultipleModifier" : "Mixed";
}

export function selectionKind(scene: Scene | null, keys: readonly SelectionKey[]): SelectionKind | null {
  if (!scene || keys.length === 0) return null;
  if (keys.length === 1) {
    const key = keys[0];
    const object = scene.objects[key[0]];
    if (modifier(scene, key)) return "SingleModifier";
    if (object.volumes.length * object.instances.length === 1) return "SingleFullObject";
    if (object.volumes.length === 1) return "SingleFullInstance";
    return "SingleVolume";
  }
  const byObject = new Map<number, SelectionKey[]>();
  for (const key of keys) {
    const group = byObject.get(key[0]) ?? [];
    group.push(key);
    byObject.set(key[0], group);
  }
  if (byObject.size === 1) {
    const [objectIndex, group] = [...byObject.entries()][0];
    return kindOneObject(scene, objectIndex, group);
  }
  let total = 0;
  for (const objectIndex of byObject.keys()) {
    const object = scene.objects[objectIndex];
    total += object.volumes.length * object.instances.length;
  }
  return total === keys.length ? "MultipleFullObject" : "Mixed";
}

/** `Selection::is_single_full_instance`: all volumes of one instance, regardless of mode. */
export function singleFullInstance(scene: Scene | null, keys: readonly SelectionKey[]) {
  if (!scene || keys.length === 0) return false;
  const [object, , instance] = keys[0];
  if (!keys.every((key) => key[0] === object && key[2] === instance)) return false;
  return new Set(keys.map((key) => key[1])).size === scene.objects[object].volumes.length;
}

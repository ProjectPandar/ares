import type { Scene } from "@ares-slicer/wasm";
import type { FilamentSelection } from "./filamentAssignment";
import { deselectAll, selectTargets } from "./selection";
import { currentSelectionMode, setSelectionMode, type SelectionMode } from "./selectionMode";
import { useApp } from "./store";
import { takeSnapshot } from "./undoRedo";

/** One drawn volume hit by the rectangle picking pass, in the original's volume order. */
export type RectangleHit = {
  objectId: number;
  objectIndex: number;
  volumeId: number;
  volumeIndex: number;
  instance: number;
  isModifier: boolean;
};

type VolumeRecord = RectangleHit & { key: string };
type SelectionType =
  | "Empty"
  | "SingleModifier"
  | "SingleFullObject"
  | "SingleFullInstance"
  | "SingleVolume"
  | "MultipleVolume"
  | "MultipleModifier"
  | "MultipleFullInstance"
  | "MultipleFullObject"
  | "Mixed";

const keyOf = (objectId: number, volumeId: number, instance: number) => `${objectId}:${volumeId}:${instance}`;

function sceneVolumes(scene: Scene): Map<string, VolumeRecord> {
  const volumes = new Map<string, VolumeRecord>();
  for (const [objectIndex, object] of scene.objects.entries()) {
    for (const [volumeIndex, volume] of object.volumes.entries()) {
      const isModifier = volume.type !== "ModelPart";
      for (let instance = 0; instance < object.instances.length; instance++) {
        const key = keyOf(object.id, volume.id, instance);
        volumes.set(key, {
          key,
          objectId: object.id,
          objectIndex,
          volumeId: volume.id,
          volumeIndex,
          instance,
          isModifier,
        });
      }
    }
  }
  return volumes;
}

function expandTargets(scene: Scene, targets: readonly FilamentSelection[], volumes: Map<string, VolumeRecord>) {
  const selected = new Set<string>();
  for (const target of targets) {
    const object = scene.objects.find(({ id }) => id === target.object);
    if (!object) continue;
    const instances = target.instance === undefined ? object.instances.map((_, index) => index) : [target.instance];
    const objectVolumes =
      target.volume === undefined ? object.volumes : object.volumes.filter(({ id }) => id === target.volume);
    for (const volume of objectVolumes) {
      for (const instance of instances) {
        const key = keyOf(object.id, volume.id, instance);
        if (volumes.has(key)) selected.add(key);
      }
    }
  }
  return selected;
}

/** `Selection::update_type` (`Selection.cpp:2317-2455`), including its mode reset to Instance. */
function updateType(selected: Set<string>, records: Map<string, VolumeRecord>, scene: Scene, mode: SelectionMode) {
  let type: SelectionType = "Empty";
  if (selected.size === 1) {
    const first = records.get([...selected][0]);
    if (first) {
      const object = scene.objects[first.objectIndex];
      if (first.isModifier) type = "SingleModifier";
      else if (object.volumes.length * object.instances.length === 1) {
        type = "SingleFullObject";
        mode = "instance";
      } else if (object.volumes.length === 1) {
        type = "SingleFullInstance";
        mode = "instance";
      } else type = "SingleVolume";
    }
  } else if (selected.size > 1) {
    const list = [...selected].map((key) => records.get(key)!).filter(Boolean);
    const byObject = new Map<number, VolumeRecord[]>();
    for (const record of list) {
      const group = byObject.get(record.objectIndex) ?? [];
      group.push(record);
      byObject.set(record.objectIndex, group);
    }
    if (byObject.size === 1) {
      const [objectIndex, group] = [...byObject.entries()][0];
      const object = scene.objects[objectIndex];
      const instances = new Set(group.map(({ instance }) => instance)).size;
      const modifiers = group.filter(({ isModifier }) => isModifier).length;
      if (object.volumes.length * object.instances.length === group.length) {
        type = "SingleFullObject";
        mode = "instance";
      } else if (instances === 1) {
        if (object.volumes.length === group.length) {
          type = "SingleFullInstance";
          mode = "instance";
        } else if (modifiers === 0) type = "MultipleVolume";
        else if (modifiers === group.length) type = "MultipleModifier";
      } else if (instances > 1 && instances * object.volumes.length === group.length) {
        type = "MultipleFullInstance";
        mode = "instance";
      }
    } else {
      let count = 0;
      for (const [objectIndex] of byObject) {
        const object = scene.objects[objectIndex];
        count += object.volumes.length * object.instances.length;
      }
      if (count === selected.size) {
        type = "MultipleFullObject";
        mode = "instance";
      }
    }
  }
  return { type, mode };
}

function isAnyModifier(type: SelectionType) {
  return type === "SingleModifier" || type === "MultipleModifier";
}

function isAnyVolume(type: SelectionType) {
  return type === "SingleVolume" || type === "MultipleVolume";
}

function volumeOrder(records: Map<string, VolumeRecord>) {
  return (left: string, right: string) => {
    const a = records.get(left)!;
    const b = records.get(right)!;
    return a.objectIndex - b.objectIndex || a.volumeIndex - b.volumeIndex || a.instance - b.instance;
  };
}

function singleInstanceIndex(selected: Set<string>, records: Map<string, VolumeRecord>) {
  if (selected.size === 0) return -1;
  const list = [...selected].map((key) => records.get(key)!);
  const object = list[0].objectIndex;
  const instance = list[0].instance;
  return list.every((record) => record.objectIndex === object && record.instance === instance) ? instance : -1;
}

/** `Selection::add` (`Selection.cpp:193-259`) over the current selected volume set and mode. */
function addHit(
  hit: RectangleHit,
  selected: Set<string>,
  state: { mode: SelectionMode; type: SelectionType },
  records: Map<string, VolumeRecord>,
  scene: Scene,
  volumeSelectionMode: SelectionMode,
) {
  const record = records.get(keyOf(hit.objectId, hit.volumeId, hit.instance));
  if (!record) return;
  const keepInstanceMode = state.mode === "instance";
  let needsReset = isAnyModifier(state.type) && !record.isModifier;
  if (!needsReset && (isAnyModifier(state.type) || isAnyVolume(state.type))) {
    const firstKey = [...selected].sort(volumeOrder(records))[0];
    const first = records.get(firstKey);
    if (first && (first.objectIndex !== record.objectIndex || first.instance !== record.instance)) needsReset = true;
  }
  if (needsReset) {
    selected.clear();
    state.type = "Empty";
  }
  if (!keepInstanceMode) state.mode = record.isModifier ? "volume" : volumeSelectionMode;
  if (state.mode === "volume") {
    if (
      record.volumeIndex >= 0 &&
      (selected.size === 0 || record.instance === singleInstanceIndex(selected, records))
    ) {
      selected.add(record.key);
    }
  } else {
    const object = scene.objects[record.objectIndex];
    const keys = object.volumes.map((volume) => keyOf(object.id, volume.id, record.instance));
    if (!keys.every((key) => selected.has(key))) {
      state.mode = "instance";
      for (const key of keys) selected.add(key);
    }
  }
  Object.assign(state, updateType(selected, records, scene, state.mode));
}

function removeHit(
  hit: RectangleHit,
  selected: Set<string>,
  state: { mode: SelectionMode; type: SelectionType },
  records: Map<string, VolumeRecord>,
  scene: Scene,
) {
  if (state.mode === "volume") selected.delete(keyOf(hit.objectId, hit.volumeId, hit.instance));
  else {
    for (const key of [...selected]) {
      const record = records.get(key)!;
      if (record.objectId === hit.objectId && record.instance === hit.instance) selected.delete(key);
    }
  }
  Object.assign(state, updateType(selected, records, scene, state.mode));
}

function canonicalTargets(selected: Set<string>, records: Map<string, VolumeRecord>, scene: Scene) {
  const targets: FilamentSelection[] = [];
  for (const [objectIndex, object] of scene.objects.entries()) {
    const objectKeys = [...selected]
      .map((key) => records.get(key)!)
      .filter((record) => record.objectIndex === objectIndex);
    if (objectKeys.length === 0) continue;
    if (objectKeys.length === object.volumes.length * object.instances.length) {
      targets.push({ object: object.id });
      continue;
    }
    const remaining = new Set(objectKeys.map(({ key }) => key));
    for (let instance = 0; instance < object.instances.length; instance++) {
      const instanceKeys = object.volumes.map((volume) => keyOf(object.id, volume.id, instance));
      if (instanceKeys.every((key) => remaining.has(key))) {
        targets.push({ object: object.id, instance });
        for (const key of instanceKeys) remaining.delete(key);
      }
    }
    for (const volume of object.volumes) {
      const volumeKeys = object.instances
        .map((_, instance) => keyOf(object.id, volume.id, instance))
        .filter((key) => remaining.has(key));
      if (volumeKeys.length === 0) continue;
      if (volumeKeys.length === object.instances.length) {
        targets.push({ object: object.id, volume: volume.id });
        for (const key of volumeKeys) remaining.delete(key);
      } else {
        for (const key of volumeKeys) {
          const record = records.get(key)!;
          targets.push({ object: object.id, instance: record.instance, volume: volume.id });
          remaining.delete(key);
        }
      }
    }
  }
  return targets;
}

function targetCovering(targets: readonly FilamentSelection[], hit: RectangleHit) {
  return (
    targets.find(
      (target) =>
        target.object === hit.objectId &&
        (target.volume === undefined || target.volume === hit.volumeId) &&
        (target.instance === undefined || target.instance === hit.instance),
    ) ?? targets.at(-1)
  );
}

/** `GLCanvas3D::_update_selection_from_hover` (`GLCanvas3D.cpp:12870-12960`), Select state. */
export function selectByRectangle(
  hits: readonly RectangleHit[],
  options: { volumeMode: boolean; ctrl: boolean; deselect?: boolean; click?: boolean },
) {
  const { scene, filamentSelection } = useApp.getState();
  if (!scene) return;
  if (hits.length === 0) {
    if (!options.ctrl && !options.deselect && !options.click) deselectAll();
    return;
  }
  const records = sceneVolumes(scene);
  const selected = expandTargets(scene, filamentSelection, records);
  const initial = updateType(selected, records, scene, currentSelectionMode());
  const state = { mode: initial.mode, type: initial.type };
  const modifiersOnly = hits.every(({ isModifier }) => isModifier);
  if (options.deselect) {
    const containsAny = hits.some((hit) => selected.has(keyOf(hit.objectId, hit.volumeId, hit.instance)));
    if (!containsAny) return;
    takeSnapshot("Unselect by rectangle");
    for (const hit of hits) removeHit(hit, selected, state, records, scene);
  } else {
    const containsAll = hits.every((hit) => selected.has(keyOf(hit.objectId, hit.volumeId, hit.instance)));
    if (containsAll) return;
    takeSnapshot("Select by rectangle");
    if (!options.ctrl) {
      selected.clear();
      state.type = "Empty";
    }
    const volumeSelectionMode: SelectionMode = options.volumeMode ? "volume" : "instance";
    for (const hit of hits) {
      if (modifiersOnly) {
        const key = keyOf(hit.objectId, hit.volumeId, hit.instance);
        if (selected.has(key)) continue;
        state.mode = "volume";
        selected.add(key);
        Object.assign(state, updateType(selected, records, scene, state.mode));
      } else {
        addHit(hit, selected, state, records, scene, volumeSelectionMode);
      }
    }
  }
  const targets = canonicalTargets(selected, records, scene);
  const lastHit = [...hits].reverse().find((hit) => selected.has(keyOf(hit.objectId, hit.volumeId, hit.instance)));
  const active = lastHit ? targetCovering(targets, lastHit) : targets.at(-1);
  selectTargets(targets, active);
  setSelectionMode(state.mode);
}

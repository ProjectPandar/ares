import type { InstanceKey, OptionMap, OptionValue, PlaterSession, Scene, SceneObject } from "@ares-slicer/wasm";
import { useEffect, useState } from "react";
import { applyLayout, dropObjects } from "../state/plates";
import { dropParts } from "../state/partsOps";
import { sameTarget, type FilamentSelection } from "../state/filamentAssignment";
import { useApp } from "../state/store";
import { tabValues } from "../state/typedSettings";
import { usePresetValues } from "./ProcessSettings";

export type FlushMenu = {
  values: OptionMap | null;
  overrides: Record<string, OptionValue>;
  options: Record<string, string> | undefined;
};

export type DropMenu = {
  allVolumes: boolean;
  volumeParts: [number, number, number][];
  volumeObjects: number[];
  volumeAutoDrop: boolean;
  dropSelection: InstanceKey[];
  dropEnabled: boolean;
};

export function menuTargets(
  scene: Scene | null,
  selection: readonly FilamentSelection[],
  objectId: number,
  instance: number | undefined,
  volume: number | undefined,
): FilamentSelection[] {
  if (!scene) return [];
  const target = { object: objectId, volume, instance };
  return selection.some((item) => sameTarget(item, target)) ? [...selection] : [target];
}

function useDropMenu(
  plater: PlaterSession | null,
  scene: Scene | null,
  targets: readonly FilamentSelection[],
  volume: number | undefined,
): DropMenu {
  const objects = scene?.objects;
  const allVolumes = targets.length > 0 && targets.every(({ volume: item }) => item !== undefined);
  const volumeParts: [number, number, number][] = allVolumes
    ? targets
        .map(({ object: id, instance, volume: part }) => {
          const index = objects?.findIndex(({ id: sceneId }) => sceneId === id) ?? -1;
          const volumeIndex = objects?.[index]?.volumes.findIndex(({ id: volumeId }) => volumeId === part) ?? -1;
          return [index, instance ?? 0, volumeIndex] as [number, number, number];
        })
        .filter(([index, , volumeIndex]) => index >= 0 && volumeIndex >= 0)
    : [];
  const volumeObjects = [...new Set(volumeParts.map(([index]) => index))];
  const volumeAutoDrop = volumeObjects.every((index) => objects?.[index]?.instances[0]?.auto_drop !== false);
  const dropSelection: InstanceKey[] =
    volume !== undefined
      ? []
      : targets.flatMap(({ object: id, instance }) => {
          const index = objects?.findIndex(({ id: sceneId }) => sceneId === id) ?? -1;
          if (index < 0) return [];
          if (instance !== undefined) return [[index, instance] as InstanceKey];
          return objects![index].instances.map((_, item) => [index, item] as InstanceKey);
        });
  const dropKey = dropSelection.map(([itemObject, itemInstance]) => `${itemObject}:${itemInstance}`).join(";");
  const volumeKey = volumeParts.map((part) => part.join(":")).join(";");
  const queryKey = `${allVolumes ? "v" : "i"}:${allVolumes ? volumeKey : dropKey}`;
  const [canDrop, setCanDrop] = useState<{ key: string; value: boolean } | null>(null);
  useEffect(() => {
    if (!plater) return;
    let stale = false;
    const pairs = dropKey
      ? dropKey.split(";").map((pair): [number, number] => {
          const [object, instance] = pair.split(":").map(Number);
          return [object, instance];
        })
      : [];
    const parts = volumeKey
      ? volumeKey.split(";").map((part): [number, number, number] => {
          const [object, instance, itemVolume] = part.split(":").map(Number);
          return [object, instance, itemVolume];
        })
      : [];
    const query = allVolumes
      ? parts.length > 0 && plater.canDropParts(parts)
      : pairs.length > 0 && plater.canDropObjects(pairs);
    const pending = query === false ? Promise.resolve(false) : query;
    void pending
      .then((value) => {
        if (!stale) setCanDrop({ key: queryKey, value });
      })
      .catch(() => {
        if (!stale) setCanDrop({ key: queryKey, value: false });
      });
    return () => {
      stale = true;
    };
  }, [plater, allVolumes, dropKey, volumeKey, queryKey]);
  return {
    allVolumes,
    volumeParts,
    volumeObjects,
    volumeAutoDrop,
    dropSelection,
    dropEnabled: canDrop?.key === queryKey && canDrop.value,
  };
}

export function useObjectMenuState(
  scene: Scene | null,
  selection: readonly FilamentSelection[],
  objectId: number,
  instance: number | undefined,
  volume: number | undefined,
) {
  const plater = useApp((state) => state.plater);
  const presetSelection = useApp((state) => state.presetSelection);
  const overrides = useApp((state) => (state.presetSelection ? state.processDraft : state.overrides));
  const typed = useApp((state) => state.typedSettings);
  const preset = usePresetValues(presetSelection);
  const targets = menuTargets(scene, selection, objectId, instance, volume);
  const objectIndex = scene?.objects.findIndex(({ id }) => id === objectId) ?? -1;
  const wholeObject = volume === undefined && instance === undefined && targets.length === 1 && objectIndex >= 0;
  const [flushResult, setFlushResult] = useState<{ object: number; shown: boolean } | null>(null);
  useEffect(() => {
    if (!wholeObject || !plater || objectIndex < 0) return;
    let stale = false;
    void plater
      .showsFlushOptions(objectIndex)
      .then((shown) => !stale && setFlushResult({ object: objectIndex, shown }));
    return () => {
      stale = true;
    };
  }, [plater, objectIndex, wholeObject]);
  const flushShown = flushResult?.object === objectIndex && flushResult.shown;
  const settings = scene?.settings ?? null;
  const values = presetSelection ? preset.values : settings && typed ? tabValues(settings, typed, "process") : null;
  const object = objectIndex >= 0 ? scene?.objects[objectIndex] : undefined;
  const flush: FlushMenu | null =
    wholeObject && flushShown && object ? { values, overrides, options: object.options } : null;
  const flushPending = wholeObject && flushResult?.object !== objectIndex;
  const drop = useDropMenu(plater, scene, targets, volume);
  return { targets, objectIndex, flush, flushPending, drop };
}

export function flushEnabled(flush: FlushMenu) {
  const global = (key: string) => flush.overrides[key] ?? flush.values?.[key];
  return global("enable_prime_tower") === true || global("enable_prime_tower") === "1";
}

export function flushChecked(flush: FlushMenu, optionKey: string) {
  const global = (key: string) => flush.overrides[key] ?? flush.values?.[key];
  const value = flush.options?.[optionKey] ?? global(optionKey);
  return value === true || value === "1";
}

export async function toggleFlushOption(object: number, key: string, checked: boolean) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  const layout = await plater.setObjectOption(object, key, checked ? "0" : "1");
  if (useApp.getState().plater === plater) applyLayout(layout, currentPlate);
}

export function dropObjectsSelection(drop: DropMenu) {
  if (drop.allVolumes) return dropParts(drop.volumeParts);
  return dropObjects(drop.dropSelection);
}

export type SceneObjectOption = SceneObject["options"];

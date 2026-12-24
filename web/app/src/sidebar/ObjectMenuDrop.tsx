import type { InstanceKey, PlaterSession, SceneObject } from "@ares-slicer/wasm";
import { useEffect, useState } from "react";
import { dropObjects } from "../state/plates";
import { dropParts } from "../state/partsOps";
import { setAutoDrop } from "../state/printable";

type DropTarget = { object: number; instance?: number; volume?: number };

function dropVolumeParts(
  sceneObjects: readonly SceneObject[] | undefined,
  targets: readonly DropTarget[],
  allVolumes: boolean,
): [number, number, number][] {
  if (!allVolumes) return [];
  return targets
    .map(({ object: id, instance, volume }) => {
      const index = sceneObjects?.findIndex(({ id: sceneId }) => sceneId === id) ?? -1;
      const volumeIndex = sceneObjects?.[index]?.volumes.findIndex(({ id: volumeId }) => volumeId === volume) ?? -1;
      return [index, instance ?? 0, volumeIndex] as [number, number, number];
    })
    .filter(([index, , volumeIndex]) => index >= 0 && volumeIndex >= 0);
}

function dropInstanceSelection(
  sceneObjects: readonly SceneObject[] | undefined,
  targets: readonly DropTarget[],
  volume: number | undefined,
): InstanceKey[] {
  if (volume !== undefined) return [];
  return targets.flatMap(({ object: id, instance }) => {
    const index = sceneObjects?.findIndex(({ id: sceneId }) => sceneId === id) ?? -1;
    if (index < 0) return [];
    if (instance !== undefined) return [[index, instance] as InstanceKey];
    return sceneObjects![index].instances.map((_, item) => [index, item] as InstanceKey);
  });
}

/** `Selection::can_drop` (`Selection.cpp:570-573`) for the menu's current targets. */
function useDropEnabled(
  plater: PlaterSession | null,
  allVolumes: boolean,
  volumeParts: readonly [number, number, number][],
  selection: readonly InstanceKey[],
): boolean {
  const dropKey = selection.map(([itemObject, itemInstance]) => `${itemObject}:${itemInstance}`).join(";");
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
          const [object, instance, volume] = part.split(":").map(Number);
          return [object, instance, volume];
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
  return canDrop?.key === queryKey && canDrop.value;
}

/** The object/part/multi-selection menu's Drop targets and `Selection::can_drop` state. */
export function useDropMenu(
  plater: PlaterSession | null,
  sceneObjects: readonly SceneObject[] | undefined,
  targets: readonly DropTarget[],
  volume: number | undefined,
  onClose: () => void,
) {
  const allVolumes = targets.length > 0 && targets.every(({ volume: item }) => item !== undefined);
  const volumeParts = dropVolumeParts(sceneObjects, targets, allVolumes);
  const volumeObjects = [...new Set(volumeParts.map(([index]) => index))];
  const volumeAutoDrop = volumeObjects.every((index) => sceneObjects?.[index]?.instances[0]?.auto_drop !== false);
  const dropSelection = dropInstanceSelection(sceneObjects, targets, volume);
  const dropEnabled = useDropEnabled(plater, allVolumes, volumeParts, dropSelection);
  const onDropSelection = () => {
    onClose();
    void dropObjects(dropSelection);
  };
  return { allVolumes, volumeParts, volumeObjects, volumeAutoDrop, dropSelection, dropEnabled, onDropSelection };
}

/** `MenuFactory::append_menu_item_drop` (`GUI_Factories.cpp:2478-2496`). */
export function DropItem({ disabled, onDrop }: { disabled: boolean; onDrop: () => void }) {
  return (
    <button type="button" role="menuitem" disabled={disabled} onClick={onDrop}>
      Drop
    </button>
  );
}

/** Part menu Drop and multi-volume Drop + Auto Drop (`GUI_Factories.cpp:1873, :2251, :2271`). */
export function VolumeDropItems({
  slicing,
  canDrop,
  onClose,
  parts,
  objects,
  autoDrop,
}: {
  slicing: boolean;
  canDrop: boolean;
  onClose: () => void;
  parts: readonly [number, number, number][];
  objects: readonly number[];
  autoDrop: boolean;
}) {
  return (
    <>
      <DropItem
        disabled={slicing || !canDrop || parts.length === 0}
        onDrop={() => {
          onClose();
          void dropParts(parts);
        }}
      />
      {parts.length > 0 && objects.length > 0 && (
        <button
          type="button"
          role="menuitemcheckbox"
          aria-checked={autoDrop}
          title="Automatically drops the selected parts to the build plate"
          disabled={slicing}
          onClick={() => {
            onClose();
            void setAutoDrop(objects, !autoDrop);
          }}
        >
          Auto Drop
        </button>
      )}
    </>
  );
}

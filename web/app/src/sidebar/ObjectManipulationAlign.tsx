import { useState } from "react";
import type { CoordinateType, Scene } from "@ares-slicer/wasm";
import { alignInstances, distributeInstances, type AlignKind, type DistributeKind } from "../state/alignOps";
import { alignParts, distributeParts } from "../state/partsOps";
import { partsSelection } from "../state/partsSelection";
import { useApp } from "../state/store";

type AlignParentName = "selection" | "plate";

const ALIGN_ITEMS: { label: string; alignType: AlignKind; z?: boolean }[] = [
  { label: "Align left", alignType: "left" },
  { label: "Align left-right center", alignType: "centerX" },
  { label: "Align right", alignType: "right" },
  { label: "Align front", alignType: "front" },
  { label: "Align front-back center", alignType: "centerY" },
  { label: "Align back", alignType: "back" },
  { label: "Align bottom", alignType: "bottom", z: true },
  { label: "Align top-bottom center", alignType: "centerZ", z: true },
  { label: "Align top", alignType: "top", z: true },
];

const DISTRIBUTE_ITEMS: { label: string; distributeType: DistributeKind; z?: boolean }[] = [
  { label: "Distribute left-right", distributeType: "x" },
  { label: "Distribute front-back", distributeType: "y" },
  { label: "Distribute top-bottom", distributeType: "z", z: true },
];

function onOnePlate(scene: Scene | null, keys: readonly [number, number][]) {
  if (!scene || keys.length === 0) return false;
  let plate: number | null = null;
  for (const [object, instance] of keys) {
    const id = scene.objects[object]?.id;
    const found = scene.plates.findIndex(({ instances }) =>
      instances.some(([objectId, instanceId]) => objectId === id && instanceId === instance),
    );
    if (id === undefined || found < 0 || (plate !== null && plate !== found)) return false;
    plate = found;
  }
  return plate !== null;
}

/**
 * The Move gizmo panel's align reference combo, align buttons and distribute row
 * (`GizmoObjectManipulation.cpp:928-1010`, `GLGizmoAlignment.cpp:533-542, 621-629, 719-764`):
 * one selected instance in Instance mode aligns/distributes its model parts within Selection and
 * aligns the whole instance to Plate; a Volume selection aligns parts to the parent Object at any
 * Z. Whole copies on different plates cannot align to Plate; the reference resets when "can align
 * within" changes.
 */
export function ObjectManipulationAlign({
  object,
  disabled,
  coordinates,
}: {
  /** The panel object's index. */
  object: number;
  /** Whether an action is running (slicing). */
  disabled: boolean;
  /** The selected World/Object frame (`GizmoObjectManipulation.cpp:936`). */
  coordinates: CoordinateType;
}) {
  const scene = useApp((state) => state.scene);
  const selection = useApp((state) => state.filamentSelection);
  const conflict = useApp((state) => state.listSelectionConflict !== null);
  const parts = partsSelection(scene, selection);
  const partsUsable = parts && parts.object === object ? parts : null;
  const partSelected = selection.some((target) => target.volume !== undefined);
  const invalidParts = partSelected && !partsUsable;
  const partCount = partsUsable && !partsUsable.disabled ? partsUsable.count : 0;

  const instanceKeys: [number, number][] = [];
  if (!partSelected) {
    for (const target of selection) {
      const index = scene?.objects.findIndex(({ id }) => id === target.object) ?? -1;
      if (index < 0) continue;
      const entries =
        target.instance !== undefined
          ? [[index, target.instance] as [number, number]]
          : scene!.objects[index].instances.map((_, instance) => [index, instance] as [number, number]);
      for (const key of entries)
        if (!instanceKeys.some(([o, i]) => o === key[0] && i === key[1])) instanceKeys.push(key);
    }
  }
  const autoDrop = instanceKeys.some(([index]) => scene?.objects[index]?.instances[0]?.auto_drop ?? true);
  const plateOk = onOnePlate(scene, instanceKeys);
  const canAlignWithin = invalidParts ? false : partsUsable ? partCount >= 2 : instanceKeys.length >= 2;
  const [reference, setReference] = useState<{ can: boolean; value: AlignParentName | null }>({
    can: canAlignWithin,
    value: null,
  });
  if (reference.can !== canAlignWithin) setReference({ can: canAlignWithin, value: null });
  const chosen = reference.can === canAlignWithin ? reference.value : null;
  const parent: AlignParentName = canAlignWithin ? (chosen ?? "selection") : "plate";
  const parentLabel = partsUsable?.mode === "volume" ? "Object" : "Plate";
  const partsAtParent = partsUsable !== null && (partsUsable.mode === "volume" || parent === "selection");

  const alignDisabled = (item: { z?: boolean }) => {
    if (disabled || invalidParts || conflict) return true;
    if (parent === "selection") {
      if (item.z && !partsUsable && autoDrop) return true;
      return partsUsable ? partCount < 2 : instanceKeys.length < 2;
    }
    if (item.z) {
      if (partsUsable?.mode !== "volume") return true;
    }
    if (partsUsable?.mode === "volume") return partCount < 1;
    return !plateOk || instanceKeys.length < 1;
  };
  const distributeDisabled = (item: { z?: boolean }) => {
    if (disabled || invalidParts || conflict) return true;
    if (partsUsable) return partCount < 3;
    return instanceKeys.length < 3 || (Boolean(item.z) && autoDrop);
  };

  return (
    <div className="manipulation" role="group" aria-label="Align">
      <span className="manipulation-title">Align</span>
      <select
        className="option-field"
        aria-label="Align reference"
        value={parent}
        disabled={disabled}
        onChange={(event) => setReference({ can: canAlignWithin, value: event.target.value as AlignParentName })}
      >
        {canAlignWithin && <option value="selection">Selection</option>}
        <option value="plate">{parentLabel}</option>
      </select>
      {ALIGN_ITEMS.map((item) => (
        <button
          key={item.label}
          type="button"
          className="side-button"
          disabled={alignDisabled(item)}
          onClick={() => {
            if (partsAtParent)
              void alignParts(
                partsUsable!.object,
                partsUsable!.instance,
                partsUsable!.volumes,
                partsUsable!.mode,
                item.alignType,
                partsUsable!.mode === "volume" ? parent : "selection",
                coordinates,
              );
            else void alignInstances(instanceKeys, item.alignType, parent, coordinates);
          }}
        >
          {item.label}
        </button>
      ))}
      {DISTRIBUTE_ITEMS.map((item) => (
        <button
          key={item.label}
          type="button"
          className="side-button"
          disabled={distributeDisabled(item)}
          onClick={() => {
            if (partsUsable)
              void distributeParts(
                partsUsable.object,
                partsUsable.instance,
                partsUsable.volumes,
                partsUsable.mode,
                item.distributeType,
                coordinates,
              );
            else void distributeInstances(instanceKeys, item.distributeType, coordinates);
          }}
        >
          {item.label}
        </button>
      ))}
    </div>
  );
}

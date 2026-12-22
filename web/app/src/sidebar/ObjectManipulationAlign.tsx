import { useState } from "react";
import {
  alignBack,
  alignCenterX,
  alignCenterY,
  alignFront,
  alignLeft,
  alignRight,
  alignToPlate,
} from "../state/plates";
import { alignParts } from "../state/partsOps";
import { partsSelection } from "../state/partsSelection";
import { useApp } from "../state/store";

type AlignParentName = "selection" | "plate";
type AlignType = "left" | "centerX" | "right" | "front" | "centerY" | "back" | "bottom" | "centerZ" | "top";
type PlateAlignType = "left" | "centerX" | "right" | "front" | "centerY" | "back";

const ITEMS: { label: string; alignType: PlateAlignType; selection: (objects: readonly number[]) => Promise<void> }[] =
  [
    { label: "Align left", alignType: "left", selection: alignLeft },
    { label: "Align left-right center", alignType: "centerX", selection: alignCenterX },
    { label: "Align right", alignType: "right", selection: alignRight },
    { label: "Align front", alignType: "front", selection: alignFront },
    { label: "Align front-back center", alignType: "centerY", selection: alignCenterY },
    { label: "Align back", alignType: "back", selection: alignBack },
  ];

const PARTS_ITEMS: { label: string; alignType: AlignType; z?: boolean }[] = [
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

/**
 * The Move gizmo panel's align reference combo and align buttons
 * (`GizmoObjectManipulation.cpp:954-1010`): "Selection" aligns within the
 * panel object's instances, "Plate" (or "Object" for a parts Volume selection,
 * `GLGizmoAlignment.cpp:666-670`) aligns to the parent, and Z has no parent
 * form (`:740-741`). Below two items the combo drops "Selection" and forces
 * parent mode (`:966-968`).
 */
export function ObjectManipulationAlign({
  object,
  instances,
  disabled,
}: {
  /** The panel object's index. */
  object: number;
  /** The panel object's instance count, for the two-item selection rule. */
  instances: number;
  /** Whether an action is running (slicing). */
  disabled: boolean;
}) {
  const scene = useApp((state) => state.scene);
  const selection = useApp((state) => state.filamentSelection);
  const parts = partsSelection(scene, selection);
  const partsVolume = parts && parts.object === object && parts.mode === "volume" ? parts : null;
  const [chosen, setChosen] = useState<AlignParentName | null>(null);
  const alignDisabled = disabled || (partsVolume?.disabled ?? false);
  const canAlignWithin = partsVolume ? partsVolume.count >= 2 : instances >= 2;
  const parent: AlignParentName = canAlignWithin ? (chosen ?? "selection") : "plate";
  const parentLabel = partsVolume ? "Object" : "Plate";
  return (
    <div className="manipulation" role="group" aria-label="Align">
      <span className="manipulation-title">Align</span>
      <select
        className="option-field"
        aria-label="Align reference"
        value={parent}
        disabled={alignDisabled}
        onChange={(event) => setChosen(event.target.value as AlignParentName)}
      >
        {canAlignWithin && <option value="selection">Selection</option>}
        <option value="plate">{parentLabel}</option>
      </select>
      {partsVolume
        ? PARTS_ITEMS.map((item) => (
            <button
              key={item.label}
              type="button"
              className="side-button"
              disabled={alignDisabled || (item.z && parent === "plate") || (parent === "selection" && !canAlignWithin)}
              onClick={() =>
                void alignParts(
                  partsVolume.object,
                  partsVolume.instance,
                  partsVolume.volumes,
                  "volume",
                  item.alignType,
                  parent,
                )
              }
            >
              {item.label}
            </button>
          ))
        : ITEMS.map((item) => (
            <button
              key={item.label}
              type="button"
              className="side-button"
              disabled={alignDisabled}
              onClick={() =>
                void (parent === "plate" ? alignToPlate(item.alignType, [object]) : item.selection([object]))
              }
            >
              {item.label}
            </button>
          ))}
    </div>
  );
}

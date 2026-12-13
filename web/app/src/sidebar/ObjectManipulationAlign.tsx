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

type AlignParentName = "selection" | "plate";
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

/**
 * The Move gizmo panel's align reference combo and X/Y align buttons
 * (`GizmoObjectManipulation.cpp:954-975`, `:1009`): "Selection" aligns
 * within the panel object's instances, "Plate" (the last mode) aligns
 * them to the holding plate (`align_parent=true`; Z has no plate form,
 * `GLGizmoAlignment.cpp:740-741`). Below two instances the combo drops
 * "Selection" and forces plate mode (`:966-968`), so its buttons are
 * enabled per `can_align(type, true)` there.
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
  const [chosen, setChosen] = useState<AlignParentName | null>(null);
  const parent: AlignParentName = instances >= 2 ? (chosen ?? "selection") : "plate";
  return (
    <div className="manipulation" role="group" aria-label="Align">
      <span className="manipulation-title">Align</span>
      <select
        className="option-field"
        aria-label="Align reference"
        value={parent}
        disabled={disabled}
        onChange={(event) => setChosen(event.target.value as AlignParentName)}
      >
        {instances >= 2 && <option value="selection">Selection</option>}
        <option value="plate">Plate</option>
      </select>
      {ITEMS.map((item) => (
        <button
          key={item.label}
          type="button"
          className="side-button"
          disabled={disabled}
          onClick={() => void (parent === "plate" ? alignToPlate(item.alignType, [object]) : item.selection([object]))}
        >
          {item.label}
        </button>
      ))}
    </div>
  );
}

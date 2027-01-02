import type { CoordinateType } from "@ares-slicer/wasm";
import { applyRefreshed } from "./platerOps";
import { useApp } from "./store";
import { discardSnapshot, structuralEdit, takeSnapshot } from "./undoRedo";

type AlignType = "front" | "back" | "left" | "right" | "centerX" | "centerY" | "bottom" | "centerZ" | "top";
type DistributeType = "x" | "y" | "z";

const ALIGN_AXIS: Record<AlignType, "X" | "Y" | "Z"> = {
  left: "X",
  right: "X",
  centerX: "X",
  front: "Y",
  back: "Y",
  centerY: "Y",
  bottom: "Z",
  top: "Z",
  centerZ: "Z",
};

const ALIGN_OPERATION: Record<Exclude<AlignType, "centerX" | "centerY" | "centerZ">, string> = {
  left: "Align X Min",
  right: "Align X Max",
  front: "Align Y Min",
  back: "Align Y Max",
  bottom: "Align Z Min",
  top: "Align Z Max",
};

/** The `take_snapshot` names of `GLGizmoAlignment.cpp:104-250`. */
function alignSnapshot(type: AlignType, parent: "selection" | "plate") {
  const axis = ALIGN_AXIS[type];
  const center = type === "centerX" || type === "centerY" || type === "centerZ";
  if (center) return parent === "plate" ? `Align to parent center ${axis}` : `Align Parts Center ${axis}`;
  const operation = ALIGN_OPERATION[type];
  return parent === "plate" ? `align to parent node ${operation}` : operation;
}

/** Parts-mode align (`GLGizmoAlignment.cpp:120-445`): selection or parent object target. */
export async function alignParts(
  object: number,
  instance: number,
  volumes: readonly number[],
  mode: "instance" | "volume",
  alignType: AlignType,
  parent: "selection" | "plate",
  coordinates: CoordinateType,
) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  takeSnapshot(alignSnapshot(alignType, parent));
  try {
    const edit = await structuralEdit(
      plater.alignParts(object, instance, volumes, mode, alignType, parent, coordinates),
    );
    applyRefreshed(plater, edit, currentPlate);
  } catch {
    await discardSnapshot();
  }
}

/** Parts-mode distribute (`GLGizmoAlignment.cpp:447-531`). */
export async function distributeParts(
  object: number,
  instance: number,
  volumes: readonly number[],
  mode: "instance" | "volume",
  distributeType: DistributeType,
  coordinates: CoordinateType,
) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  takeSnapshot(`Distribute ${distributeType.toUpperCase()}`);
  try {
    const edit = await structuralEdit(
      plater.distributeParts(object, instance, volumes, mode, distributeType, coordinates),
    );
    applyRefreshed(plater, edit, currentPlate);
  } catch {
    await discardSnapshot();
  }
}

/** The part/multi-volume menu's "Drop" (Selection::drop volume mode, "Move object" snapshot). */
export async function dropParts(parts: readonly [number, number, number][]) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  takeSnapshot("Move object");
  try {
    const edit = await structuralEdit(plater.dropParts(parts));
    applyRefreshed(plater, edit, currentPlate);
  } catch {
    await discardSnapshot();
  }
}

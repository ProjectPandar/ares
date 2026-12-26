import type { CoordinateType } from "@ares-slicer/wasm";
import { applyLayout } from "./plates";
import { useApp } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

export type AlignKind = "front" | "back" | "left" | "right" | "centerX" | "centerY" | "bottom" | "centerZ" | "top";
export type DistributeKind = "x" | "y" | "z";

/** Align selected whole instances (`GLGizmoAlignment::align_objects`, `:57-76`). */
export async function alignInstances(
  instances: readonly (readonly [number, number])[],
  alignType: AlignKind,
  parent: "selection" | "plate",
  coordinates: CoordinateType,
) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  takeSnapshot();
  try {
    const layout = await plater.alignInstances(instances, alignType, parent, coordinates);
    if (useApp.getState().plater === plater) applyLayout(layout, currentPlate);
  } catch {
    if (useApp.getState().plater === plater) await discardSnapshot();
  }
}

/** Distribute selected whole instances (`GLGizmoAlignment::distribute_objects`, `:78-94`). */
export async function distributeInstances(
  instances: readonly (readonly [number, number])[],
  distributeType: DistributeKind,
  coordinates: CoordinateType,
) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  takeSnapshot();
  try {
    const layout = await plater.distributeInstances(instances, distributeType, coordinates);
    if (useApp.getState().plater === plater) applyLayout(layout, currentPlate);
  } catch {
    if (useApp.getState().plater === plater) await discardSnapshot();
  }
}

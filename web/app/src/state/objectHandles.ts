import type { CoordinateType, InstanceFrame } from "@ares-slicer/wasm";
import type { InstanceRef } from "../viewport/instanceDrag";
import { useApp } from "./store";

/** The handle frame and Object move axes of one copy (`Selection.cpp:1126-1200`, `Geometry.cpp:431-464`). */
export function instanceFrame(target: InstanceRef, coordinates: CoordinateType = "object"): Promise<InstanceFrame> {
  return useApp.getState().plater!.instanceFrame(target.object, target.instance, coordinates);
}

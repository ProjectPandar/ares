import type { PartVolumeType, PrimitiveShape } from "./types.js";

/** Add Primitive / Add Part edits and the Change Type result request. */
export type PrimitiveEdit =
  | { op: "addPrimitive"; shape: PrimitiveShape; size: number[]; selectionActive: boolean }
  | {
      op: "addPart";
      object: number;
      instance: number;
      shape: PrimitiveShape;
      size: number[];
      volumeType: PartVolumeType;
    };

export type SetPartTypeRequest = {
  id: number;
  kind: "platerSetPartType";
  sessionId: number;
  selection: readonly (readonly [number, number])[];
  target: PartVolumeType;
};

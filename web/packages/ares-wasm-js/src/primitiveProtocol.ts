import type { ModelFileDecisions, PartVolumeType, PrimitiveShape } from "./types.js";

/** Add Primitive / Add Part edits and the Change Type result request. */
export type PrimitiveEdit =
  | { op: "addPrimitive"; shape: PrimitiveShape; size: number[]; selectionActive: boolean }
  | { op: "checkPrimitiveSize"; shape: PrimitiveShape; size: number[] }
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
  check?: boolean;
};

export type ModelFileRequest =
  | { id: number; kind: "readModelFile"; input: Uint8Array; filename: string }
  | { id: number; kind: "dropModelFile"; handleId: number }
  | {
      id: number;
      kind: "platerAddModelFile";
      sessionId: number;
      handles: { handleId: number; decisions: ModelFileDecisions }[];
      mergeFiles: boolean;
      autoDrop: boolean;
    }
  | {
      id: number;
      kind: "platerLoadPartFile";
      sessionId: number;
      object: number;
      instance: number;
      filename: string;
      input: Uint8Array;
      volumeType: PartVolumeType;
    };

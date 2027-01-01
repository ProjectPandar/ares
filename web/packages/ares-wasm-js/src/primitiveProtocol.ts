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

export type GeometryFileReadRequest = {
  id: number;
  kind: "geometryFileRead";
  handleId: number;
  geometry: "model" | "step" | "threeMf";
  input: Uint8Array;
  filename: string;
  catalog?: string | number;
  selection?: string;
  options?: string;
  currentCatalog?: string;
  linearDeflection?: number;
  angleDeflection?: number;
  splitCompound?: boolean;
};

export type ModelFileRequest =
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
      kind: "platerPrepareGeometryFiles";
      sessionId: number;
      preparedId: number;
      handles: { handleId: number; decisions: ModelFileDecisions }[];
      mergeFiles: boolean;
      autoDrop: boolean;
    }
  | {
      id: number;
      kind: "platerAddGeometryFiles";
      sessionId: number;
      preparedId: number;
      answers: boolean[];
    }
  | { id: number; kind: "platerDiscardGeometryFiles"; sessionId: number; preparedId: number }
  | {
      id: number;
      kind: "platerLoadPartFile";
      sessionId: number;
      object: number;
      instance: number;
      filename: string;
      input: Uint8Array;
      volumeType: PartVolumeType;
    }
  | {
      id: number;
      kind: "platerReplaceVolumeWithModelFile";
      sessionId: number;
      object: number;
      volume: number;
      handleId: number;
      filename: string;
      keepPainting: boolean;
    }
  | {
      id: number;
      kind: "platerReplaceAllVolumesWithModelFiles";
      sessionId: number;
      targets: readonly (readonly [number, number])[];
      handles: { handleId: number; decisions: ModelFileDecisions }[];
      filenames: string[];
      keepPainting: boolean;
    };

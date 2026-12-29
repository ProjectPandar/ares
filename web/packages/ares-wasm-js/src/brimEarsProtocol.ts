import type { PlaterLayout } from "./types.js";

export interface BrimEarEntry {
  position: [number, number, number];
  headFrontRadius: number;
  selected: boolean;
  normal: [number, number, number];
  isError: boolean;
}

export interface BrimEarExPolygon {
  contour: [number, number][];
  holes: [number, number][][];
}

export interface BrimEarsView {
  objectId: number;
  objectIndex: number;
  instance: number;
  entries: BrimEarEntry[];
  firstLayer: BrimEarExPolygon[];
  detectionRadiusMax: number;
  newPointHeadRadius: number;
  maxAngle: number;
  detectionRadius: number;
  selectionEmpty: boolean;
  invalidCount: number;
  brimNotPainted: boolean;
}

export type BrimEarsOperation =
  | { op: "open"; object: number; instance: number }
  | { op: "view" }
  | { op: "close" }
  | { op: "add"; position: [number, number, number] }
  | { op: "select"; index: number }
  | { op: "unselect"; index: number }
  | { op: "clearSelection" }
  | { op: "selectAll" }
  | { op: "dragStart"; index: number | null }
  | { op: "dragTo"; position: [number, number, number] }
  | { op: "dragMoved" }
  | { op: "dragPrepareSnapshot" }
  | { op: "dragEnd" }
  | { op: "deleteSelected" }
  | { op: "deleteAll" }
  | { op: "setNewRadius"; value: number }
  | { op: "setSelectedRadius"; value: number }
  | { op: "wheelRadius"; up: boolean }
  | { op: "setMaxAngle"; value: number }
  | { op: "setDetectionRadius"; value: number }
  | { op: "autoGenerateArea"; area: number }
  | { op: "autoGenerateFinish" }
  | { op: "setBrimTypePainted" };

export interface BrimEarsResponse {
  view: BrimEarsView | null;
  layout?: PlaterLayout;
  dragMoved?: boolean;
}

export interface BrimEarsWorkerRequest {
  id: number;
  kind: "platerBrimEars";
  sessionId: number;
  operation: BrimEarsOperation;
  globalOverrides?: Record<string, string | string[]>;
}

/** Selected page (`BedShapeDialog.cpp:101-127`). */
export type BedShapePage = "rectangle" | "circle" | "custom";

/** Serialized `BedShapeDialog` state; text fields are the shown strings. */
export type BedShapeState = {
  /** The WASM dialog session; opaque to the UI. */
  sessionId: number;
  page: BedShapePage;
  pageName: string;
  rectSizeText: [string, string];
  rectOriginText: [string, string];
  diameterText: string;
  /** Empty when the upstream `NONE` sentinel is active. */
  texture: string;
  model: string;
  loadedShape: [number, number][];
  shape: [number, number][];
};

/** Values written by the printer dialog on OK (`Tab.cpp:8770-8782`). */
export type BedShapeAccept = {
  printableArea: [number, number][];
  bedCustomTexture: string;
  bedCustomModel: string;
};

/** One dialog operation; field edits follow `PointCtrl`/`TextCtrl` rules in core. */
export type BedShapeOperation =
  | { op: "setPage"; page: BedShapePage }
  | { op: "setRectSize"; x: string; y: string }
  | { op: "setRectOrigin"; x: string; y: string }
  | { op: "setDiameter"; text: string }
  | { op: "loadTexture"; value: string }
  | { op: "removeTexture" }
  | { op: "loadModel"; value: string }
  | { op: "removeModel" }
  | { op: "accept" };

/** Result of one operation and the validation message to show, if any. */
export type BedShapeResponse = {
  state: BedShapeState;
  message: string | null;
  accept: BedShapeAccept | null;
};

/** Maps one operation to the wasm session's `(op, a, b)` arguments. */
export function bedShapeArgs(operation: BedShapeOperation): [op: string, a: string, b: string] {
  switch (operation.op) {
    case "setPage":
      return ["setPage", operation.page, ""];
    case "setRectSize":
      return ["setRectSize", operation.x, operation.y];
    case "setRectOrigin":
      return ["setRectOrigin", operation.x, operation.y];
    case "setDiameter":
      return ["setDiameter", operation.text, ""];
    case "loadTexture":
      return ["loadTexture", operation.value, ""];
    case "removeTexture":
      return ["removeTexture", "", ""];
    case "loadModel":
      return ["loadModel", operation.value, ""];
    case "removeModel":
      return ["removeModel", "", ""];
    case "accept":
      return ["accept", "", ""];
  }
}

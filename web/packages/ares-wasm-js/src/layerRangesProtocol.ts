/** Height range edits of the object list (`GUI_ObjectList.cpp` layers editing). */
export type LayerRangesEdit =
  | { op: "layersEditing"; object: number }
  | {
      op: "editLayerRangeBounds";
      object: number;
      oldMin: number;
      oldMax: number;
      newMin: number;
      newMax: number;
    }
  | { op: "addLayerRangeAfterCurrent"; object: number; minZ: number; maxZ: number }
  | { op: "deleteLayerRange"; object: number; minZ: number; maxZ: number }
  | { op: "deleteAllLayerRanges"; object: number }
  | {
      op: "setLayerRangeOption";
      object: number;
      minZ: number;
      maxZ: number;
      key: string;
      value: string | undefined;
    }
  | { op: "resetLayerRangeOptions"; object: number; minZ: number; maxZ: number }
  | { op: "copyLayerRanges"; object: number; ranges?: [number, number][] }
  | { op: "pasteLayerRanges"; object: number };

/** Height range queries and the stateless bounds rule. */
export type LayerRangeWorkerRequest =
  | { id: number; kind: "parseLayerRangeBound"; text: string }
  | {
      id: number;
      kind: "platerLayerRangePlan";
      sessionId?: number;
      op: "editLayerRangeBound";
      min: number;
      max: number;
      side: "min" | "max";
      value: number;
    }
  | {
      id: number;
      kind: "platerLayerRangePlan";
      sessionId: number;
      op: "canAddLayerRangeAfterCurrent";
      object: number;
      minZ: number;
      maxZ: number;
    };

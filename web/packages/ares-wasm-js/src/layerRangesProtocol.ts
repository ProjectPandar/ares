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
  | { op: "editLayerRangeMin"; object: number; oldMin: number; oldMax: number; minZ: number }
  | { op: "editLayerRangeMax"; object: number; oldMin: number; oldMax: number; maxZ: number }
  | { op: "editLayerRangeHeight"; object: number; minZ: number; maxZ: number; layerHeight: number }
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

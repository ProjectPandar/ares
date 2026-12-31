import type { ObjectTableSort } from "@ares-slicer/wasm";

export const TITLE = "Object/Part Settings";
export const REFUSAL_TITLE = "Not available";
export const MULTI_EXTRUDER_REFUSAL =
  "Currently, the object configuration form cannot be used with a multiple-extruder printer.";
export const PASTE_SAME_COLUMN_WARNING = "One cell can only be copied to one or more cells in the same column.";
export const DEFAULT_SORT: ObjectTableSort = { column: "default", descending: false };
export type SortName = Exclude<ObjectTableSort["column"], "default">;
export let rememberedSize = { width: 1080, height: 680 };
export function setRememberedSize(width: number, height: number) {
  rememberedSize = { width, height };
}

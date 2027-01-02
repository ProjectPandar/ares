import type { PlaterLayout, Scene } from "./types.js";

export type ObjectTableColumnType = "bool" | "string" | "enum" | "int" | "float" | "percent";
export type ObjectTableValue = boolean | number | string;
export type ObjectTableRowType = "object" | "volume";
export type ObjectTableSortColumn = "default" | "name" | "filament" | "plate";

export interface ObjectTableColumnDef {
  key: string;
  header: string;
  kind: ObjectTableColumnType;
  objectOnly: boolean;
  icon: boolean;
  editable: boolean;
  fromConfig: boolean;
  category: string;
  decimals?: number | null;
  targetKey?: string;
}

export interface ObjectTableCell {
  text: string;
  value?: ObjectTableValue;
  original?: ObjectTableValue;
  modified: boolean;
  editable: boolean;
  choices?: string[];
  choiceValues?: string[];
}

export interface ObjectTableRow {
  object: number;
  volume?: number;
  objectId: number;
  volumeId?: number;
  rowType: ObjectTableRowType;
  plateIndex?: number;
  cells: ObjectTableCell[];
}

export interface ObjectTableSnapshot {
  extruderCount: number;
  columns: ObjectTableColumnDef[];
  rows: ObjectTableRow[];
  filamentChoices: string[];
}

export interface ObjectTableRowRef {
  object: number;
  volume?: number;
}

export interface ObjectTableSort {
  column: ObjectTableSortColumn;
  descending?: boolean;
}

export interface ObjectTableOutcome {
  changed: number;
  warning?: string;
}

export interface ObjectTableEditResult {
  outcome: ObjectTableOutcome;
  layout: PlaterLayout;
  scene: Scene;
}

export interface ObjectTablePasteCell {
  row: ObjectTableRowRef;
  value: unknown;
}

export interface ObjectTablePastePlan {
  warning?: string;
  cells: ObjectTablePasteCell[];
}

export interface ObjectTableSideOption {
  key: string;
  label?: string;
  priority: number;
  modified: boolean;
}

export interface ObjectTableSideCategory {
  name: string;
  options: ObjectTableSideOption[];
}

export interface ObjectTableSidePanel {
  categories: ObjectTableSideCategory[];
  inherited: Record<string, string>;
  overrides: Record<string, string>;
}

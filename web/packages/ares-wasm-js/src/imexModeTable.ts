/** Printer settings IMEX mode table types (`IMEXModesCtrl.cpp`, `Tab.cpp:6190-6319`). */
export type ImexModeRole = "primary" | "copy" | "mirror" | "span";

export interface ImexModeTableInput {
  names: string[];
  activeTools: string[];
  gcodes: string[];
  builtNames?: string[];
  savedNames?: string[];
  savedActiveTools?: string[];
  savedGcodes?: string[];
  gantryCount: number;
  toolsPerGantry: number;
  toolLayout: string;
}

export interface ImexModeTool {
  tool: number;
  label: string;
  role: ImexModeRole | null;
  offered: ImexModeRole[];
  enabled: boolean;
}

export interface ImexModeTableRow {
  index: number;
  name: string;
  label: string;
  gcode: string;
  primary: boolean;
  mayRemove: boolean;
  hasReset: boolean;
  resetDirty: boolean;
  suggestions: string[];
  tools: ImexModeTool[];
}

export interface ImexModeTable {
  names: string[];
  activeTools: string[];
  gcodes: string[];
  builtNames: string[];
  savedNames: string[];
  savedActiveTools: string[];
  savedGcodes: string[];
  gantryCount: number;
  toolsPerGantry: number;
  toolLayout: string;
  legend: ImexModeRole[];
  rows: ImexModeTableRow[];
}

export type ImexModeTableAction =
  | { kind: "add" }
  | { kind: "rename"; row: number; name: string }
  | { kind: "cycleTool"; row: number; tool: number }
  | { kind: "setGcode"; row: number; gcode: string }
  | { kind: "remove"; row: number }
  | { kind: "resetRow"; row: number };

export interface ImexModeTableUpdate {
  table: ImexModeTable;
  removedModes: string[];
  changed: boolean;
}

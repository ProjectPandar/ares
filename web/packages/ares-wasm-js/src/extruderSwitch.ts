/** The printer, project and process options the print tab's extruder switch reads (Tab.cpp:8937–9097). */
export interface ProcessExtruderSwitchInput {
  modelId: string;
  bbl: boolean;
  extruderCount: number;
  extruderType: readonly string[];
  extruderVariantList: readonly string[];
  nozzleVolumeType: readonly string[];
  printExtruderId: readonly (number | string)[];
  printExtruderVariant: readonly string[];
}

/** One switch tag and the vector slot it binds, or null to keep the current one. */
export type ExtruderSwitchTag = { label: string; slot: number | null };

/** The tags, none when the switch is inactive, and the slot bound without a switch. */
export type ProcessExtruderSwitch = { tags: ExtruderSwitchTag[]; slot: number | null };

export type ExtruderSwitchRequest =
  | { id: number; kind: "processExtruderSwitch"; config: string }
  | { id: number; kind: "processExtruderSyncColumns"; config: string; tagIndex: number };

export interface SyncColumn {
  title: string;
  name: string;
  slot: number;
}
export interface SyncColumns {
  columns: SyncColumn[];
  source: number;
  toolheads: boolean;
}
export interface SyncVariantRow {
  option: string;
  values: (string | null)[];
}

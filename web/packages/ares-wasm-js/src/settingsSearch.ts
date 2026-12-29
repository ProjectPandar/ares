/** One scored settings-search result (Search.cpp FoundOption). */
export interface SettingsSearchMatch {
  /** Option key without the extruder `#index`. */
  key: string;
  kind: "process" | "filament" | "printer";
  /** `category : group : label` when multi-category, else `group : label`. */
  label: string;
  /** `label` with matched runs wrapped in `<b>...</b>`. */
  marked: string;
  score: number;
  group: string;
  /** Effective category/page (`Extruder N` for expanded extruder entries). */
  category: string;
  page: string;
  line: string;
  tooltip: string;
  extruderIndex: number | null;
}

/** One settings option entry of the search catalog assembled from PrintConfigDef + layouts. */
export interface SettingsSearchEntry {
  key: string;
  kind: SettingsSearchMatch["kind"];
  label: string;
  group: string;
  category: string;
  line: string;
  mode: "simple" | "advanced" | "expert" | "develop";
  tooltip: string;
  /** Printer Extruder page entry repeated per nozzle as `Extruder 1`/`Extruder 2`. */
  extruder: boolean;
}

export interface SettingsSearchCatalog {
  extruderCount: number;
  entries: SettingsSearchEntry[];
}

import type {
  ConfigOptionDef,
  SettingsSearchCatalog,
  SettingsSearchEntry,
  SettingsSearchMatch,
} from "@ares-slicer/wasm";
import type { LayoutPage, LayoutRow } from "./layoutTypes";
import { FILAMENT_PAGES, PRINTER_PAGES } from "./presetLayout";
import { PROCESS_PAGES } from "./processLayout";
import { bedShapeSearchEntries } from "./bedShapeSearch";

type SearchKind = SettingsSearchMatch["kind"];
type SearchEntry = SettingsSearchEntry & { icon?: string; row_label?: string };

let cache: { defs: ReadonlyMap<string, ConfigOptionDef>; extruderCount: number; json: string } | undefined;

const rowLabel = (row: LayoutRow) => (row.kind === "separator" ? undefined : row.label);

const rowOptions = (row: LayoutRow) => (row.kind === "line" ? row.options : row.kind === "separator" ? [] : [row]);

function entries(kind: SearchKind, pages: readonly LayoutPage[], defs: ReadonlyMap<string, ConfigOptionDef>) {
  const out: SearchEntry[] = [];
  for (const page of pages) {
    for (const group of page.groups) {
      for (const row of group.rows) {
        for (const option of rowOptions(row)) {
          const def = defs.get(option.key);
          if (!def) continue;
          const label = def.full_label || def.label || option.label || rowLabel(row) || option.key;
          const line = row.kind === "line" ? row.label : (rowLabel(row) ?? def.label ?? option.key);
          const row_label =
            row.kind === "line" ? row.label : row.kind === "separator" ? "" : (row.label ?? option.label ?? "");
          out.push({
            key: option.key,
            kind,
            label,
            group: group.title,
            category: page.title,
            line,
            mode: def.mode,
            tooltip: def.tooltip ?? "",
            extruder: kind === "printer" && page.title === "Extruder",
            icon: group.icon ?? "",
            row_label,
          });
        }
      }
    }
  }
  return out;
}

/** Search catalog from the generated PrintConfigDef and existing layout pages (no duplicate labels). */
export function settingsSearchCatalogJson(defs: ReadonlyMap<string, ConfigOptionDef>, extruderCount: number): string {
  const count = Math.max(1, extruderCount);
  if (cache?.defs === defs && cache.extruderCount === count) return cache.json;
  const catalog: SettingsSearchCatalog = {
    extruderCount: count,
    entries: [
      ...entries("process", PROCESS_PAGES, defs),
      ...entries("filament", FILAMENT_PAGES, defs),
      ...entries("printer", PRINTER_PAGES, defs),
      ...bedShapeSearchEntries(defs),
    ],
  };
  const json = JSON.stringify(catalog);
  cache = { defs, extruderCount: count, json };
  return json;
}

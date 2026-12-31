import type { ConfigOptionDef, ConfigOptionMode, PresetCompare, PresetKind } from "@ares-slicer/wasm";
import { FILAMENT_OPTIONS_WITH_VARIANT } from "./compareVariants";
import { presetRowPlacement } from "./presetChangeLayout";
import { presetValueText } from "./presetValueText";

export interface CompareRow {
  key: string;
  label: string;
  oldFull: string;
  newFull: string;
  oldText: string;
  newText: string;
  oldColor?: string;
  newColor?: string;
  long: boolean;
}

export interface CompareGroup {
  title: string;
  icon: string;
  rows: CompareRow[];
}

const RANK: Record<ConfigOptionMode, number> = { simple: 0, advanced: 1, expert: 2, develop: 3 };
const VECTOR_TYPES = new Set<ConfigOptionDef["type"]>([
  "ints",
  "ints_nullable",
  "bools",
  "bools_nullable",
  "floats",
  "floats_nullable",
  "strings",
  "percents",
  "percents_nullable",
  "floats_or_percents",
  "points",
  "enums",
  "enums_nullable",
]);

/** `SettingsIndex::append_options` / `get_option` (`SettingsIndex.cpp:70-114,204-226`). */
function shownInMode(
  kind: PresetKind,
  key: string,
  def: ConfigOptionDef | undefined,
  mode: "simple" | "advanced" | "expert",
): boolean {
  if (!def) return true;
  if (RANK[def.mode] <= RANK[mode]) return true;
  if (kind === "filament") return !FILAMENT_OPTIONS_WITH_VARIANT.has(key);
  if (key === "printable_area") return true;
  return !VECTOR_TYPES.has(def.type);
}

export interface ComparePage {
  title: string;
  icon?: string;
  groups: CompareGroup[];
}

const PAGE_ICONS: Record<PresetKind, Record<string, string>> = {
  process: {
    Quality: "custom-gcode_quality",
    Strength: "custom-gcode_strength",
    Speed: "custom-gcode_speed",
    Support: "custom-gcode_support",
    Multimaterial: "custom-gcode_multi_material",
    Others: "custom-gcode_other",
  },
  filament: {
    Filament: "custom-gcode_filament",
    Cooling: "custom-gcode_cooling_fan",
    "Setting Overrides": "custom-gcode_setting_override",
    Advanced: "custom-gcode_advanced",
    Multimaterial: "custom-gcode_multi_material",
    Dependencies: "advanced",
    Notes: "custom-gcode_note",
  },
  machine: {
    "Basic information": "custom-gcode_object-info",
    "Machine G-code": "custom-gcode_gcode",
    Multimaterial: "custom-gcode_multi_material",
    Extruder: "custom-gcode_extruder",
    "Motion ability": "custom-gcode_motion",
    Notes: "custom-gcode_note",
  },
};

/** `DiffViewCtrl::get_short_string` (`UnsavedChangesDialog.cpp:738-753`). */
export function shortValue(full: string): { text: string; long: boolean } {
  if (full.length === 0 || full.startsWith("#") || (!full.includes("\n") && full.length < 30))
    return { text: full, long: false };
  let max = 30;
  const newline = full.indexOf("\n");
  if (newline >= 0 && newline < max) max = newline;
  return { text: `${full.slice(0, max)}...`, long: true };
}

function compareRow(key: string, label: string, oldFull: string, newFull: string): CompareRow {
  const oldShort = shortValue(oldFull);
  const newShort = shortValue(newFull);
  const oldColor = oldFull.startsWith("#") ? oldFull : undefined;
  const newColor = newFull.startsWith("#") ? newFull : undefined;
  const oldText = oldColor ? "" : newColor ? "Undefined" : oldShort.text;
  const newText = newColor ? "" : oldColor ? "Undefined" : newShort.text;
  return {
    key,
    label,
    oldFull,
    newFull,
    oldText,
    newText,
    oldColor,
    newColor,
    long: oldShort.long || newShort.long,
  };
}

/** Group the comparison rows into the category/group tree of `DiffViewCtrl`. */
export function comparePages(
  kind: PresetKind,
  result: PresetCompare | null,
  defs: ReadonlyMap<string, ConfigOptionDef>,
  mode: "simple" | "advanced" | "expert",
): ComparePage[] {
  if (!result || result.rows.length === 0) return [];
  const pages: ComparePage[] = [];
  for (const row of result.rows) {
    const base = row.key.split("#")[0];
    const def = defs.get(base);
    if (!shownInMode(kind, base, def, mode)) continue;
    const placement = presetRowPlacement(kind, row.key, def, row);
    const pageTitle = placement.page;
    const groupTitle = placement.group;
    let page = pages.find((item) => item.title === pageTitle);
    if (!page) {
      page = {
        title: pageTitle,
        icon:
          PAGE_ICONS[kind][pageTitle] ??
          (pageTitle === "General" ? PAGE_ICONS.machine["Basic information"] : undefined),
        groups: [],
      };
      pages.push(page);
    }
    let group = page.groups.find((item) => item.title === groupTitle);
    if (!group) {
      group = { title: groupTitle, icon: "node_dot", rows: [] };
      page.groups.push(group);
    }
    group.rows.push(
      compareRow(
        row.key,
        placement.label,
        presetValueText(row.key, row.old, defs),
        presetValueText(row.key, row.new, defs),
      ),
    );
  }
  return pages;
}

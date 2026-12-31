import type { ConfigOptionDef, PresetChangeRow, PresetCompare, PresetKind } from "@ares-slicer/wasm";
import { presetRowPlacement } from "./presetChangeLayout";
import { FILAMENT_PAGES, PRINTER_PAGES } from "./presetLayout";
import { presetValueText } from "./presetValueText";
import { PROCESS_PAGES } from "./processLayout";
import type { LayoutPage } from "./layoutTypes";

export interface CompareRow {
  key: string;
  label: string;
  oldText: string;
  newText: string;
}

export interface CompareGroup {
  title: string;
  icon?: string;
  rows: CompareRow[];
}

export interface ComparePage {
  title: string;
  icon?: string;
  groups: CompareGroup[];
}

const pagesFor = (kind: PresetKind): LayoutPage[] =>
  kind === "process" ? PROCESS_PAGES : kind === "filament" ? FILAMENT_PAGES : PRINTER_PAGES;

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

const GROUP_ICONS: Record<PresetKind, Record<string, Record<string, string>>> = Object.fromEntries(
  (["machine", "filament", "process"] as PresetKind[]).map((kind) => [
    kind,
    Object.fromEntries(
      pagesFor(kind).map((page) => [
        page.title,
        Object.fromEntries(page.groups.map((group) => [group.title, group.icon ?? ""])),
      ]),
    ),
  ]),
) as Record<PresetKind, Record<string, Record<string, string>>>;

/** Group the comparison rows into the category/group tree of `DiffViewCtrl`. */
export function comparePages(
  kind: PresetKind,
  result: PresetCompare | null,
  defs: ReadonlyMap<string, ConfigOptionDef>,
): ComparePage[] {
  if (!result || result.rows.length === 0) return [];
  const pages: ComparePage[] = [];
  for (const row of result.rows) {
    const base = row.key.split("#")[0];
    const def = defs.get(base);
    const placement = presetRowPlacement(kind, row.key, def, row as PresetChangeRow);
    const pageTitle = placement.page;
    const groupTitle = placement.group;
    let page = pages.find((item) => item.title === pageTitle);
    if (!page) {
      page = {
        title: pageTitle,
        icon: PAGE_ICONS[kind][pageTitle] ?? (pageTitle === "General" ? "param_information" : undefined),
        groups: [],
      };
      pages.push(page);
    }
    let group = page.groups.find((item) => item.title === groupTitle);
    if (!group) {
      group = {
        title: groupTitle,
        icon: GROUP_ICONS[kind][pageTitle]?.[groupTitle] ?? (pageTitle === "General" ? "param_information" : undefined),
        rows: [],
      };
      page.groups.push(group);
    }
    group.rows.push({
      key: row.key,
      label: placement.label,
      oldText: presetValueText(row.key, row.old, defs),
      newText: presetValueText(row.key, row.new, defs),
    });
  }
  return pages;
}

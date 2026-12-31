import type { ConfigOptionDef, OptionMap, PublishKeyLists } from "@ares-slicer/wasm";
import type { LayoutOption, LayoutPage, LayoutRow } from "./layoutTypes";
import { FILAMENT_PAGES, PRINTER_PAGES } from "./presetLayout";
import { presetValueText } from "./presetValueText";
import { PROCESS_PAGES } from "./processLayout";

export type PublishRowKind = "setting" | "color" | "type";

/** One Publish dialog row: id is the published key, value the read-only text. */
export interface PublishModelRow {
  id: string;
  label: string;
  value: string;
  unit: string;
  ticked: boolean;
  bold: boolean;
  kind: PublishRowKind;
}

export interface PublishModelGroup {
  title: string;
  icon?: string;
  rows: PublishModelRow[];
}

export interface PublishModelTab {
  id: string;
  title: string;
  section: "printer" | "filament" | "process";
  slot?: number;
  mixed?: boolean;
  groups: PublishModelGroup[];
}

export interface PublishPageModel {
  tabs: PublishModelTab[];
}

export interface PublishExtruder {
  title: string;
  /** The uncompacted variant column (`extruder_variant_index`). */
  variant: number;
}

export interface PublishModelInput {
  defs: ReadonlyMap<string, ConfigOptionDef>;
  keys: PublishKeyLists;
  printer: OptionMap;
  filament: OptionMap;
  process: OptionMap;
  /** The union of the edited presets' dirty options (`collect_dirty_settings_keys`). */
  dirtyKeys: readonly string[];
  /** 0-based filament slots the project uses (`project_used_filament_slots`). */
  usedSlots: readonly number[];
  filamentTitles?: Readonly<Record<number, string>>;
  printerExtruders?: readonly PublishExtruder[];
  processExtruders?: readonly PublishExtruder[];
}

const rowOptions = (row: LayoutRow): LayoutOption[] =>
  row.kind === "line" ? row.options : row.kind === "separator" ? [] : [row];

const sorted = (rows: PublishModelRow[]) => rows.sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));

const rawText = (value: unknown, index?: number): string => {
  if (value === undefined || value === null) return "";
  if (Array.isArray(value)) {
    const at = index === undefined ? 0 : index < value.length ? index : 0;
    return value[at] === undefined || value[at] === null ? "" : String(value[at]);
  }
  return String(value);
};

const rawList = (value: unknown): unknown[] =>
  Array.isArray(value) ? value : value === undefined || value === null ? [] : [value];

function textRow(
  id: string,
  label: string,
  value: string,
  unit: string,
  ticked: boolean,
  kind: PublishRowKind = "setting",
): PublishModelRow {
  const suffix = unit === "%" && value.endsWith("%") ? "" : unit;
  return { id, label, value, unit: suffix, ticked, bold: ticked, kind };
}

function optionRow(
  id: string,
  key: string,
  valueKey: string,
  values: OptionMap,
  defs: ReadonlyMap<string, ConfigOptionDef>,
  keys: PublishKeyLists,
  dirty: ReadonlySet<string>,
  tickedKey = id,
): PublishModelRow | null {
  if (keys.denylist.includes(key)) return null;
  const def = defs.get(key);
  if (!def) return null;
  const label = def.full_label || def.label;
  if (!label) return null;
  const value = presetValueText(valueKey, values[key], defs);
  return textRow(id, label, value, def.sidetext ?? "", dirty.has(tickedKey));
}

function layoutPage(pages: readonly LayoutPage[], title: string): LayoutPage | undefined {
  return pages.find((page) => page.title === title);
}

function defaultExtruders(count: number): PublishExtruder[] {
  const size = Math.max(1, count);
  return Array.from({ length: size }, (_, index) => ({
    title: size > 1 ? `Extruder ${index + 1}` : "Extruder",
    variant: index,
  }));
}

function printerTabs(input: PublishModelInput, dirty: ReadonlySet<string>): PublishModelTab[] {
  const page = layoutPage(PRINTER_PAGES, "Extruder");
  if (!page) return [];
  const nozzles = rawList(input.printer.nozzle_diameter).length;
  const extruders = input.printerExtruders ?? defaultExtruders(nozzles);
  const added = new Set<string>();
  const tabs: PublishModelTab[] = [];
  for (const extruder of extruders) {
    const groups = new Map<string, PublishModelGroup>();
    for (const group of page.groups) {
      if (group.title !== "Retraction" && group.title !== "Z-Hop") continue;
      for (const row of group.rows) {
        for (const option of rowOptions(row)) {
          if (!input.keys.allowlist.includes(option.key)) continue;
          const id = `${option.key}#${extruder.variant}`;
          if (added.has(id)) continue;
          const result = optionRow(id, option.key, id, input.printer, input.defs, input.keys, dirty);
          if (!result) continue;
          added.add(id);
          const current = groups.get(group.title) ?? { title: group.title, icon: group.icon, rows: [] };
          current.rows.push(result);
          groups.set(group.title, current);
        }
      }
    }
    if (groups.size === 0) continue;
    const output = [...groups.values()].map((group) => ({ ...group, rows: sorted(group.rows) }));
    tabs.push({ id: `printer:${extruder.variant}`, title: extruder.title, section: "printer", groups: output });
  }
  return tabs;
}

function normalizeType(value: string, defs: ReadonlyMap<string, ConfigOptionDef>): string {
  const types = defs.get("filament_type")?.enum_values ?? [];
  if (!value || types.includes(value)) return value;
  const base = value.split(" ")[0];
  return types.includes(base) ? base : value;
}

function mixedLabel(values: OptionMap, slot: number): string {
  const components = rawText(values.filament_mixed_components, slot)
    .split(",")
    .map((token) => Number.parseInt(token, 10))
    .filter((value) => Number.isFinite(value));
  if (components.length === 0) return "Mixed filament";
  const gradient = ["1", "true"].includes(rawText(values.filament_mixed_gradient, slot).toLowerCase());
  const ratios = rawText(values.filament_mixed_sublayer_ratios, slot)
    .split(",")
    .map((token) => Number.parseFloat(token))
    .filter((value) => Number.isFinite(value));
  const shares = ratios.length === components.length ? ratios : components.map(() => 1 / components.length);
  return components
    .map((component, index) => (gradient ? `${component}` : `${component} (${Math.round(shares[index] * 100)}%)`))
    .join(gradient ? " → " : " + ");
}

function filamentTabs(input: PublishModelInput, dirty: ReadonlySet<string>): PublishModelTab[] {
  const page = layoutPage(FILAMENT_PAGES, "Setting Overrides");
  if (!page) return [];
  const slots = [...new Set(input.usedSlots)].sort((a, b) => a - b);
  const names = rawList(input.filament.filament_settings_id);
  const types = rawList(input.filament.filament_type);
  const tabs: PublishModelTab[] = [];
  for (const slot of slots) {
    const mixed = ["1", "true"].includes(rawText(input.filament.filament_is_mixed, slot).toLowerCase());
    if (mixed) {
      tabs.push({
        id: `filament:${slot}`,
        title: mixedLabel(input.filament, slot),
        section: "filament",
        slot,
        mixed: true,
        groups: [],
      });
      continue;
    }
    const name = input.filamentTitles?.[slot] ?? rawText(names[slot]).split("@")[0].trim();
    const type = rawText(types[slot]);
    const title = name || type || "Material";
    const color = rawText(input.filament.filament_colour, slot);
    const groups: PublishModelGroup[] = [
      {
        title: "Material",
        icon: "custom-gcode_filament",
        rows: [
          textRow("filament_colour", "Color", color, "", false, "color"),
          textRow("filament_type", "Type", normalizeType(type, input.defs), "", false, "type"),
        ],
      },
    ];
    const added = new Set<string>();
    for (const group of page.groups) {
      if (group.title !== "Retraction" && group.title !== "Retraction when switching material") continue;
      const rows: PublishModelRow[] = [];
      for (const row of group.rows) {
        for (const option of rowOptions(row)) {
          const base = option.key.split("#")[0];
          if (added.has(base)) continue;
          const vector = input.filament[base];
          const index = Array.isArray(vector) && vector.length > 0 && slot >= vector.length ? 0 : slot;
          const valueKey = `${base}#${index}`;
          const ticked = dirty.has(base) || dirty.has(`${base}#${slot}`) || dirty.has(`${base}#${index}`);
          const result = optionRow(base, base, valueKey, input.filament, input.defs, input.keys, dirty, valueKey);
          const rowModel = result && { ...result, ticked: result.ticked || ticked, bold: result.bold || ticked };
          if (!rowModel) continue;
          added.add(base);
          rows.push(rowModel);
        }
      }
      if (rows.length > 0) groups.push({ title: group.title, icon: group.icon, rows: sorted(rows) });
    }
    tabs.push({ id: `filament:${slot}`, title, section: "filament", slot, groups });
  }
  return tabs;
}

function processTabs(input: PublishModelInput, dirty: ReadonlySet<string>): PublishModelTab[] {
  const nozzles = rawList(input.printer.nozzle_diameter).length;
  const extruders = input.processExtruders ?? defaultExtruders(nozzles);
  const extruderGroups = extruders.map(() => new Map<string, PublishModelGroup>());
  const extruderAdded = new Set<string>();
  const pageTabs: PublishModelTab[] = [];
  const added = new Set<string>();
  for (const page of PROCESS_PAGES) {
    const pageGroups = new Map<string, PublishModelGroup>();
    for (const group of page.groups) {
      for (const row of group.rows) {
        for (const option of rowOptions(row)) {
          if (option.index !== undefined && option.index >= 0) {
            for (const [at, extruder] of extruders.entries()) {
              const id = `${option.key}#${extruder.variant}`;
              if (extruderAdded.has(id)) continue;
              const result = optionRow(id, option.key, id, input.process, input.defs, input.keys, dirty);
              if (!result) continue;
              extruderAdded.add(id);
              const groups = extruderGroups[at];
              const current = groups.get(group.title) ?? { title: group.title, icon: group.icon, rows: [] };
              current.rows.push(result);
              groups.set(group.title, current);
            }
            continue;
          }
          if (added.has(option.key)) continue;
          const result = optionRow(option.key, option.key, option.key, input.process, input.defs, input.keys, dirty);
          if (!result) continue;
          added.add(option.key);
          const current = pageGroups.get(group.title) ?? { title: group.title, icon: group.icon, rows: [] };
          current.rows.push(result);
          pageGroups.set(group.title, current);
        }
      }
    }
    if (pageGroups.size > 0) {
      const groups = [...pageGroups.values()].map((group) => ({ ...group, rows: sorted(group.rows) }));
      pageTabs.push({ id: `process:page:${page.title}`, title: page.title, section: "process", groups });
    }
  }
  const extruderTabs: PublishModelTab[] = [];
  for (const [at, extruder] of extruders.entries()) {
    const groups = [...extruderGroups[at].values()].map((group) => ({ ...group, rows: sorted(group.rows) }));
    if (groups.length > 0) {
      extruderTabs.push({
        id: `process:extruder:${extruder.variant}`,
        title: extruder.title,
        section: "process",
        groups,
      });
    }
  }
  return [...extruderTabs, ...pageTabs];
}

/**
 * The Publish dialog's page model (`PublishSettingsDialog.cpp:840-1171`): Printer, Filament and
 * Process tabs with their optgroups and rows. Dirty rows are pre-ticked and bold.
 */
export function publishPageModel(input: PublishModelInput): PublishPageModel {
  const dirty = new Set(input.dirtyKeys);
  return {
    tabs: [...printerTabs(input, dirty), ...filamentTabs(input, dirty), ...processTabs(input, dirty)],
  };
}

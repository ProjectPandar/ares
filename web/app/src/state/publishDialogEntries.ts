import type { ConfigOptionDef, OptionMap, PublishedMaterialEntry, PublishKeyLists } from "@ares-slicer/wasm";
import type { PublishPageModel } from "../sidebar/publishModel";
import { mixedComponents, normalizeFilamentType, rawSlot } from "./publishDialogValues";

export interface MaterialState {
  enable: boolean;
  full: boolean;
  color: boolean;
  type: boolean;
  keys: Record<string, boolean>;
}

export const emptyMaterial = (): MaterialState => ({ enable: false, full: false, color: false, type: false, keys: {} });

/** `GetPublishedKeys` / `GetPublishedMaterialKeys` (`PublishSettingsDialog.cpp:2244-2326`). */
export function buildPublishSelection(
  model: PublishPageModel,
  keys: PublishKeyLists,
  values: OptionMap,
  defs: ReadonlyMap<string, ConfigOptionDef>,
  settingIds: readonly string[],
  checked: ReadonlySet<string>,
  materialOf: (slot: number) => MaterialState,
) {
  const selectedKeys: string[] = [];
  for (const tab of model.tabs) {
    if (tab.section === "filament") continue;
    for (const group of tab.groups)
      for (const row of group.rows) if (row.kind === "setting" && checked.has(row.id)) selectedKeys.push(row.id);
  }
  const entries: PublishedMaterialEntry[] = [];
  for (const tab of model.tabs) {
    if (tab.section !== "filament" || tab.slot === undefined) continue;
    const slot = tab.slot;
    const state = materialOf(slot);
    if (!state.enable) continue;
    const rawType = rawSlot(values.filament_type, slot);
    const type = normalizeFilamentType(rawType, defs);
    const color = rawSlot(values.filament_colour, slot);
    const identity = {
      filament_type: rawType,
      filament_vendor: rawSlot(values.filament_vendor, slot),
      filament_id: rawSlot(values.filament_ids, slot) || rawSlot(values.filament_id, slot),
      setting_id: settingIds[slot] ?? "",
      preset_name: rawSlot(values.filament_settings_id, slot),
      slot,
    };
    if (tab.mixed) {
      entries.push({
        ...identity,
        preset_name: "",
        setting_id: "",
        keys: [...keys.mixed_keys],
        full: false,
        full_keys: [],
        publish_type: false,
        publish_type_value: "",
        publish_color: color !== "",
        color,
      });
      continue;
    }
    if (state.full) {
      entries.push({
        ...identity,
        keys: [],
        full: true,
        full_keys: [...keys.full_keys],
        publish_type: true,
        publish_type_value: type,
        publish_color: color !== "",
        color,
      });
      continue;
    }
    const selected = tab.groups
      .flatMap((group) => group.rows)
      .filter((row) => row.kind === "setting" && state.keys[row.id])
      .map((row) => row.id);
    if (selected.length === 0 && !state.type && !state.color) continue;
    entries.push({
      ...identity,
      keys: selected,
      full: false,
      full_keys: [],
      publish_type: state.type,
      publish_type_value: state.type ? type : "",
      publish_color: state.color,
      color: state.color ? color : "",
    });
  }
  return { selectedKeys, entries };
}

export interface MixedDependencyIssue {
  mixedSlot: number;
  componentSlot: number;
  reason: "disabled" | "material";
}

/** `unpublished_mixed_components` (`PublishSettingsDialog.cpp:2192-2240`). */
export function mixedDependencyIssues(
  model: PublishPageModel,
  values: OptionMap,
  materialOf: (slot: number) => MaterialState,
): MixedDependencyIssue[] {
  const issues: MixedDependencyIssue[] = [];
  const physical = new Map<number, PublishPageModel["tabs"][number]>();
  for (const tab of model.tabs)
    if (tab.section === "filament" && tab.slot !== undefined && !tab.mixed) physical.set(tab.slot, tab);
  for (const tab of model.tabs) {
    if (tab.section !== "filament" || tab.slot === undefined || !tab.mixed) continue;
    if (!materialOf(tab.slot).enable) continue;
    for (const component of mixedComponents(values, tab.slot)) {
      const componentSlot = component - 1;
      const other = physical.get(componentSlot);
      if (!other) continue;
      const state = materialOf(componentSlot);
      if (!state.enable) {
        issues.push({ mixedSlot: tab.slot, componentSlot, reason: "disabled" });
        continue;
      }
      if (state.full) continue;
      const typeRow = other.groups.flatMap((group) => group.rows).find((row) => row.kind === "type");
      if (!typeRow || !state.type) issues.push({ mixedSlot: tab.slot, componentSlot, reason: "material" });
    }
  }
  return issues.sort((a, b) => a.mixedSlot - b.mixedSlot || a.componentSlot - b.componentSlot);
}

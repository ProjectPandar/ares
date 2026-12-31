import type { OptionMap, PublishedMaterialEntry, PublishKeyLists } from "@ares-slicer/wasm";
import type { PublishPageModel } from "../sidebar/publishModel";
import { mixedComponents } from "./publishDialogValues";
import { emptyMaterial, type MaterialState } from "./publishDialogEntries";

export interface PublishPendingSelection {
  keys: string[];
  material: PublishedMaterialEntry[];
  legacy: boolean;
}

export interface PublishSelectionState {
  checked: Set<string>;
  materials: Record<number, MaterialState>;
}

const baseKey = (key: string) => key.split("#")[0]!;

function defaultSelection(model: PublishPageModel): PublishSelectionState {
  const checked = new Set<string>();
  const materials: Record<number, MaterialState> = {};
  for (const tab of model.tabs) {
    if (tab.section !== "filament") {
      for (const group of tab.groups)
        for (const row of group.rows) if (row.kind === "setting" && row.ticked) checked.add(row.id);
      continue;
    }
    if (tab.slot === undefined) continue;
    const state = emptyMaterial();
    if (!tab.mixed)
      for (const group of tab.groups)
        for (const row of group.rows) if (row.kind === "setting" && row.ticked) state.keys[row.id] = true;
    materials[tab.slot] = state;
  }
  return { checked, materials };
}

/** `apply_selection` (`PublishSettingsDialog.cpp:2090-2170`): seed from a remembered selection. */
export function applyPublishSelection(
  model: PublishPageModel,
  keys: PublishKeyLists,
  values: OptionMap,
  pending: PublishPendingSelection | null,
): PublishSelectionState {
  if (!pending) return defaultSelection(model);
  const checked = new Set<string>();
  const materials: Record<number, MaterialState> = {};
  for (const tab of model.tabs)
    if (tab.section === "filament" && tab.slot !== undefined) materials[tab.slot] = emptyMaterial();

  const mixedKeys = new Set(keys.mixed_keys.map(baseKey));
  for (const key of pending.keys) {
    const base = baseKey(key);
    const legacy = pending.legacy && key !== base && keys.print_options_with_variant.includes(base);
    for (const tab of model.tabs) {
      if (tab.section === "filament") continue;
      for (const group of tab.groups)
        for (const row of group.rows) {
          if (row.kind !== "setting") continue;
          const match = legacy ? tab.section === "process" && baseKey(row.id) === base : row.id === key;
          if (match) checked.add(row.id);
        }
    }
  }

  for (const entry of pending.material) {
    if (entry.slot < 0) continue;
    const entryMixed = entry.keys.some((key) => mixedKeys.has(baseKey(key)));
    const tab = model.tabs.find(
      (candidate) =>
        candidate.section === "filament" && candidate.slot === entry.slot && Boolean(candidate.mixed) === entryMixed,
    );
    if (!tab || tab.slot === undefined) continue;
    const slot = tab.slot;
    const current = () => materials[slot] ?? (materials[slot] = emptyMaterial());
    current().enable = true;
    if (tab.mixed) {
      for (const component of mixedComponents(values, slot)) {
        const componentSlot = component - 1;
        const state = materials[componentSlot] ?? (materials[componentSlot] = emptyMaterial());
        state.enable = true;
        state.full = true;
      }
    }
    if (entry.full && !tab.mixed) {
      current().full = true;
      continue;
    }
    for (const key of entry.keys) {
      const base = baseKey(key);
      for (const group of tab.groups)
        for (const row of group.rows)
          if (row.kind === "setting" && (row.id === base || baseKey(row.id) === base)) current().keys[row.id] = true;
    }
    if (entry.publish_type && entry.publish_type_value !== "") current().type = true;
    if (entry.publish_color && entry.color !== "") current().color = true;
  }
  return { checked, materials };
}

// Dynamic filament selector lists and the dependency rules around them
// (Plater.cpp:1319-1419,2777-2785; ConfigManipulation.cpp:635-665,1101-1131,1245).
import type { SlotColours } from "../state/filamentColours";

/** Physical-only selectors: mixed slots cannot be resolved by the engine for these keys. */
export const FILAMENT_PHYSICAL_KEYS = [
  "support_filament",
  "support_interface_filament",
  "wipe_tower_filament",
] as const;

/** Per-feature selectors: mixed slots are resolved per layer and are allowed. */
export const FILAMENT_FEATURE_KEYS = [
  "outer_wall_filament_id",
  "inner_wall_filament_id",
  "sparse_infill_filament_id",
  "internal_solid_filament_id",
  "top_surface_filament_id",
  "bottom_surface_filament_id",
] as const;

export type PhysicalFilamentSelectorKey = (typeof FILAMENT_PHYSICAL_KEYS)[number];
export type FeatureFilamentSelectorKey = (typeof FILAMENT_FEATURE_KEYS)[number];
export type FilamentSelectorKey = PhysicalFilamentSelectorKey | FeatureFilamentSelectorKey;

export const FILAMENT_SELECTOR_KEYS: readonly FilamentSelectorKey[] = [
  ...FILAMENT_PHYSICAL_KEYS,
  ...FILAMENT_FEATURE_KEYS,
];

export function isFilamentSelectorKey(key: string): key is FilamentSelectorKey {
  return (FILAMENT_SELECTOR_KEYS as readonly string[]).includes(key);
}

export function filamentSelectorAllowsMixed(key: FilamentSelectorKey): boolean {
  return (FILAMENT_FEATURE_KEYS as readonly string[]).includes(key);
}

export interface FilamentSlotChoice {
  /** 0 is Default; physical and mixed slot entries carry their 1-based slot number. */
  slot: number;
  type: string;
  mixed: boolean;
  swatch?: SlotColours;
}

export const DEFAULT_FILAMENT_CHOICE: FilamentSlotChoice = { slot: 0, type: "", mixed: false };

/** `DynamicFilamentList::update`: Default, then the included slots in slot order. */
export function filamentChoices(slots: readonly FilamentSlotChoice[], allowMixed: boolean): FilamentSlotChoice[] {
  return [DEFAULT_FILAMENT_CHOICE, ...slots.filter((slot) => allowMixed || !slot.mixed)];
}

/** `DynamicFilamentList::index_of`: an omitted or vanished slot restores Default. */
export function selectedFilamentChoice(choices: readonly FilamentSlotChoice[], value: unknown): FilamentSlotChoice {
  const slot = integerValue(value);
  return choices.find((choice) => choice.slot === slot) ?? choices[0] ?? DEFAULT_FILAMENT_CHOICE;
}

/** Keys in the plater's own copy (`Plater.cpp:7867,7872`) that are not renumbered. */
const COPIED_OTHER_KEYS: readonly FilamentSelectorKey[] = [
  "wipe_tower_filament",
  "outer_wall_filament_id",
  "inner_wall_filament_id",
  "sparse_infill_filament_id",
];

/** Keys absent from the plater's copy (`Plater.cpp:7855`): out-of-range resets to 0. */
const UNCOPIED_KEYS: readonly FilamentSelectorKey[] = [
  "internal_solid_filament_id",
  "top_surface_filament_id",
  "bottom_surface_filament_id",
];

/**
 * `reset_invalid_filament` (ConfigManipulation.cpp:645-663) without a deletion:
 * a value above the count stays except for the three uncopied keys (0); a
 * physical key on a mixed slot becomes 0.
 */
export function normalizeFilamentSelector(
  key: FilamentSelectorKey,
  value: unknown,
  count: number,
  mixed: readonly boolean[],
): number {
  const slot = integerValue(value);
  if (slot > count) return UNCOPIED_KEYS.includes(key) ? 0 : slot;
  if (slot > 0 && !filamentSelectorAllowsMixed(key) && Boolean(mixed[slot - 1])) {
    return 0;
  }
  return slot;
}

/**
 * Actual deletion effect on the edited process preset: `Plater.cpp:21488-21500`
 * rewrites only `p->config`, `TabPrint::update` resets a value above the new
 * count using that copy, and `on_config_changed` restores the preset's value
 * below the count. Merge is this rule with a replacement slot.
 */
export function remapFilamentSelectorAfterRemoval(
  key: FilamentSelectorKey,
  value: unknown,
  removedSlot: number,
  count: number,
  mixed: readonly boolean[],
): number {
  const slot = integerValue(value);
  if (slot === removedSlot) return 0;
  if (slot <= count) {
    if (slot > 0 && !filamentSelectorAllowsMixed(key) && Boolean(mixed[slot - 1])) {
      return 0;
    }
    return slot;
  }
  if (key === "support_filament" || key === "support_interface_filament") {
    return removedSlot === slot ? 0 : slot - 1;
  }
  if (COPIED_OTHER_KEYS.includes(key)) return slot;
  return 0;
}

function integerValue(value: unknown): number {
  if (typeof value === "number") return Number.isFinite(value) ? Math.trunc(value) : 0;
  if (typeof value === "boolean") return value ? 1 : 0;
  if (typeof value !== "string") return 0;
  const text = value.trim();
  if (!text) return 0;
  if (/^true$/i.test(text)) return 1;
  if (/^false$/i.test(text)) return 0;
  const parsed = Number(text);
  return Number.isFinite(parsed) ? Math.trunc(parsed) : 0;
}

function booleanValue(value: unknown): boolean {
  if (typeof value === "boolean") return value;
  if (typeof value === "number") return value !== 0;
  if (typeof value !== "string") return false;
  return ["1", "true", "yes"].includes(value.trim().toLowerCase());
}

function integerOption(values: Record<string, unknown>, key: string): number {
  return integerValue(values[key]);
}

/** `toggle_line("support_interface_not_for_body", ...)` (ConfigManipulation.cpp:1245). */
export function filamentOptionVisible(key: string, values: Record<string, unknown>): boolean {
  if (key !== "support_interface_not_for_body") return true;
  return integerOption(values, "support_interface_filament") !== 0 && integerOption(values, "support_filament") === 0;
}

/** The editable rules of ConfigManipulation.cpp:1101-1104,1131. */
export function filamentOptionEditable(key: string, values: Record<string, unknown>): boolean {
  if (key !== "support_filament" && key !== "support_interface_filament") return true;
  const support = booleanValue(values.enable_support) || integerOption(values, "raft_layers") > 0;
  if (key === "support_filament") {
    return support || integerOption(values, "skirt_loops") > 0;
  }
  const interfaceLayers =
    integerOption(values, "support_interface_top_layers") > 0 ||
    integerOption(values, "support_interface_bottom_layers") > 0;
  return support && interfaceLayers;
}

export interface ReconcileFilamentSelectorsInput {
  overrides: Record<string, unknown>;
  baseValues: Record<string, unknown>;
  slots: readonly ({ isMixed: boolean } | { mixed: boolean })[];
  removedSlot?: number;
}

/**
 * Recomputes the nine selector values in the active override map after a filament
 * change. Returns a new map only when a value changed.
 */
export function reconcileFilamentSelectors(input: ReconcileFilamentSelectorsInput): {
  overrides: Record<string, unknown>;
  changed: boolean;
} {
  const { overrides, baseValues, slots, removedSlot } = input;
  const count = slots.length;
  const mixed = slots.map((slot) => ("isMixed" in slot ? slot.isMixed : slot.mixed));
  const next = { ...overrides };
  let changed = false;
  for (const key of FILAMENT_SELECTOR_KEYS) {
    const base = integerValue(baseValues[key]);
    const value = key in overrides ? integerValue(overrides[key]) : base;
    const updated =
      removedSlot === undefined
        ? normalizeFilamentSelector(key, value, count, mixed)
        : remapFilamentSelectorAfterRemoval(key, value, removedSlot, count, mixed);
    if (updated === value) continue;
    changed = true;
    if (updated === base) delete next[key];
    else next[key] = updated;
  }
  return { overrides: changed ? next : overrides, changed };
}

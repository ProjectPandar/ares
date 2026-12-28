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

/** `reset_invalid_filament` (ConfigManipulation.cpp:644-663). */
export function normalizeFilamentSelector(
  key: FilamentSelectorKey,
  value: unknown,
  count: number,
  mixed: readonly boolean[],
  projectValue: unknown,
): number {
  const slot = integerValue(value);
  if (slot <= 0) return 0;
  const outOfRange = slot > count;
  const mixedSlot = !filamentSelectorAllowsMixed(key) && slot <= count && Boolean(mixed[slot - 1]);
  if (!outOfRange && !mixedSlot) return slot;
  if (outOfRange) return Math.max(0, integerValue(projectValue));
  return 0;
}

/**
 * The process-selector part of `Plater::on_filaments_delete` (Plater.cpp:21488-21500)
 * plus `update_print_fff_config`'s reset (ConfigManipulation.cpp:635-665). Only the
 * two global support keys are renumbered; wipe-tower and feature selectors only reset.
 */
export function remapFilamentSelectorAfterRemoval(
  key: FilamentSelectorKey,
  value: unknown,
  removedSlot: number,
  count: number,
  mixed: readonly boolean[],
  projectValue: unknown,
): number {
  let next = integerValue(value);
  if (key === "support_filament" || key === "support_interface_filament") {
    if (next === removedSlot) next = 0;
    else if (next > removedSlot) next -= 1;
  }
  return normalizeFilamentSelector(key, next, count, mixed, projectValue);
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
  projectValues: Record<string, unknown> | null;
  slots: readonly ({ isMixed: boolean } | { mixed: boolean })[];
  removedSlot?: number;
  /** Preset drafts keep a rewritten explicit value even when it equals the project fallback. */
  preserveOverrides?: boolean;
}

/**
 * Recomputes the nine selector values in the active override map after a filament
 * change. Returns a new map only when a value changed.
 */
export function reconcileFilamentSelectors(input: ReconcileFilamentSelectorsInput): {
  overrides: Record<string, unknown>;
  changed: boolean;
} {
  const { overrides, baseValues, projectValues, slots, removedSlot, preserveOverrides } = input;
  const count = slots.length;
  const mixed = slots.map((slot) => ("isMixed" in slot ? slot.isMixed : slot.mixed));
  const next = { ...overrides };
  let changed = false;
  for (const key of FILAMENT_SELECTOR_KEYS) {
    const base = integerValue(baseValues[key]);
    const value = key in overrides ? integerValue(overrides[key]) : base;
    const project = projectValues && key in projectValues ? projectValues[key] : 0;
    const updated =
      removedSlot === undefined
        ? normalizeFilamentSelector(key, value, count, mixed, project)
        : remapFilamentSelectorAfterRemoval(key, value, removedSlot, count, mixed, project);
    if (updated === value) continue;
    changed = true;
    if (updated === base && !preserveOverrides) delete next[key];
    else next[key] = updated;
  }
  return { overrides: changed ? next : overrides, changed };
}

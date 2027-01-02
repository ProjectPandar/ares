import type { FilamentSlots, OptionMap } from "@ares-slicer/wasm";

export function mixedComponents(values: OptionMap, slot: number): number[] {
  return rawSlot(values.filament_mixed_components, slot)
    .split(",")
    .map((token) => Number.parseInt(token, 10))
    .filter((component) => Number.isFinite(component) && component > 0);
}

export function slotColour(values: OptionMap, slot: number): string {
  return rawSlot(values.filament_colour, slot) || "#D9D9D9";
}

export function rawSlot(value: unknown, slot: number): string {
  if (Array.isArray(value)) {
    const item = value[slot];
    return item === undefined || item === null ? "" : String(item);
  }
  return slot === 0 && value !== undefined && value !== null ? String(value) : "";
}

export function normalizeFilamentType(value: string, defs: ReadonlyMap<string, { enum_values: string[] }>): string {
  const types = defs.get("filament_type")?.enum_values ?? [];
  if (!value || types.includes(value)) return value;
  const base = value.split(" ")[0];
  return types.includes(base ?? "") ? (base ?? "") : value;
}

/** The current session's slot views as the dialog's per-slot value arrays. */
export function slotViewValues(slotViews: FilamentSlots["slots"]): OptionMap {
  return {
    filament_is_mixed: slotViews.map((slot) => (slot.isMixed ? "1" : "0")),
    filament_colour: slotViews.map((slot) => slot.colour),
    filament_settings_id: slotViews.map((slot) => slot.preset),
    filament_mixed_gradient: slotViews.map((slot) => (slot.mixedGradient ? "1" : "0")),
    filament_mixed_gradient_range: slotViews.map((slot) => slot.mixedGradientRange),
    filament_mixed_gradient_curve: slotViews.map((slot) => slot.mixedGradientCurve),
    filament_mixed_gradient_per_part: slotViews.map((slot) => (slot.mixedGradientPerPart ? "1" : "0")),
    filament_mixed_components: slotViews.map((slot) => slot.components.join(",")),
    filament_mixed_sublayer_ratios: slotViews.map((slot) =>
      slot.percentages.map((percent) => (percent / 100).toFixed(4)).join(","),
    ),
  };
}

/** Slot views are the session's current state; they replace the opened file's arrays. */
export function applySlotViews(values: OptionMap, slotViews: FilamentSlots["slots"]): OptionMap {
  return slotViews.length > 0 ? { ...values, ...slotViewValues(slotViews) } : values;
}

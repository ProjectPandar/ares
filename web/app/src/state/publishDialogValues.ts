import type { OptionMap } from "@ares-slicer/wasm";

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
  if (typeof value === "string" && /[;,]/.test(value)) {
    const item = value.split(/[;,]/)[slot];
    return item === undefined ? "" : item.trim();
  }
  return slot === 0 && value !== undefined && value !== null ? String(value) : "";
}

export function normalizeFilamentType(value: string, defs: ReadonlyMap<string, { enum_values: string[] }>): string {
  const types = defs.get("filament_type")?.enum_values ?? [];
  if (!value || types.includes(value)) return value;
  const base = value.split(" ")[0];
  return types.includes(base ?? "") ? (base ?? "") : value;
}

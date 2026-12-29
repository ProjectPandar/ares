/**
 * The layer slider's ticks: where a plate's custom G-codes sit on the slider
 * (`IMSlider::SetTicksValues`, IMSlider.cpp:272-290) and what their markers say
 * (`draw_ticks`, :728-827).
 */
import type { LayerTick, TickType } from "@ares-slicer/wasm";

/** `IMSlider::epsilon()` (IMSlider.hpp:31). */
const EPSILON = 0.0011;

/**
 * `draw_custom_label_block`'s label per type (IMSlider.cpp:691-726). An Unknown
 * tick is drawn without a label; its marker is named after its type.
 */
const LABELS: Record<TickType, string> = {
  ColorChange: "Color",
  ToolChange: "Color",
  PausePrint: "Pause",
  Template: "Template",
  Custom: "Custom",
  Unknown: "Unknown",
};

/** A tick at its layer, as the slider holds it. */
export interface TickMarker {
  /** 0-based layer index. */
  layer: number;
  label: string;
  tick: LayerTick;
}

/**
 * `get_tick_from_value(print_z, true)` (IMSlider.cpp:1795-1805): the first layer
 * whose Z reaches the print Z less the epsilon. A tick past the top layer has
 * none and is dropped (`check_layers_slider_values`, GUI_Preview.cpp:460-475).
 */
export function tickLayer(zs: Float32Array, printZ: number): number | undefined {
  const layer = zs.findIndex((z) => z >= printZ - EPSILON);
  return layer < 0 ? undefined : layer;
}

export function tickTooltip(marker: TickMarker, machinePause: string, template: string): string {
  switch (marker.tick.type) {
    case "PausePrint":
      return `Pause: "${machinePause}"`;
    case "ToolChange":
      return "Change Filament";
    case "Template":
      return `Custom Template: "${template}"`;
    case "Custom":
      return `Custom G-code: "${marker.tick.extra}"`;
    default:
      return "";
  }
}

/**
 * The plate's ticks on the slider, in layer order. A layer keeps the first tick
 * of the set's order that lands on it, as the slider's set keyed by tick does
 * (`SetTicksValues`, IMSlider.cpp:284-288).
 */
export function tickMarkers(ticks: readonly LayerTick[], zs: Float32Array): TickMarker[] {
  const byLayer = new Map<number, TickMarker>();
  for (const tick of ticks) {
    const layer = tickLayer(zs, tick.printZ);
    if (layer === undefined || byLayer.has(layer)) continue;
    byLayer.set(layer, { layer, label: LABELS[tick.type], tick });
  }
  return [...byLayer.values()].sort((left, right) => left.layer - right.layer);
}

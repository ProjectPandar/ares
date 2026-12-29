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

export function tickTooltip(marker: TickMarker, machinePause: string, template: string, previousTime = ""): string {
  let body: string;
  switch (marker.tick.type) {
    case "PausePrint":
      body = `Pause: "${machinePause}"`;
      break;
    case "ToolChange":
      body = "Change Filament";
      break;
    case "Template":
      body = `Custom Template: "${template}"`;
      break;
    case "Custom":
      body = `Custom G-code: "${marker.tick.extra}"`;
      break;
    default:
      return "";
  }
  return previousTime ? `${previousTime}\n${body}` : body;
}

/** `short_and_splitted_time` (IMSlider.cpp:132-168) over `get_time_dhms` (Utils.hpp:624-646). */
export function shortAndSplittedTime(seconds: number): string {
  const f32 = Math.fround;
  let rest = f32(seconds);
  const days = Math.trunc(f32(rest / 86400));
  rest = f32(rest - f32(f32(days) * 86400));
  const hours = Math.trunc(f32(rest / 3600));
  rest = f32(rest - f32(f32(hours) * 3600));
  const minutes = Math.trunc(f32(rest / 60));
  rest = f32(rest - f32(f32(minutes) * 60));
  const whole = Math.trunc(rest);
  if (days > 0) return `${days}d${hours}h${minutes}m`;
  if (hours > 0) return `${hours}h${minutes}m${whole}s`;
  if (minutes > 0) return `${minutes}m${whole}s`;
  return `${whole}s`;
}

export interface LayerTimeTable {
  /** `IMSlider::m_layers_times`: cumulative seconds per layer. */
  times: number[];
  /** `IMSlider::m_layers_values`: sorted distinct slider Zs for multi-extruder sparse layers. */
  values: number[] | null;
}

/** `IMSlider::SetLayersTimes` (IMSlider.cpp:327-348). */
export function layerTimeTable(
  layerTimes: Float32Array,
  zs: Float32Array,
  totalTime: number,
  multiExtruder: boolean,
): LayerTimeTable {
  if (layerTimes.length === 0) return { times: [], values: null };
  const times = [layerTimes[0]];
  for (let i = 1; i < layerTimes.length; i++) times.push(times[i - 1] + layerTimes[i]);
  let values: number[] | null = null;
  if (multiExtruder && zs.length !== layerTimes.length) {
    values = [...new Set(Array.from(zs))].sort((left, right) => left - right);
    while (times.length < values.length) times.push(totalTime);
  }
  return { times, values };
}

function lowerBound(sorted: ArrayLike<number>, target: number): number {
  let low = 0;
  let high = sorted.length;
  while (low < high) {
    const middle = (low + high) >>> 1;
    if (sorted[middle] < target) low = middle + 1;
    else high = middle;
  }
  return low;
}

/** `IMSlider::get_label(tick, ltEstimatedTime)` (IMSlider.cpp:1737-1768). */
export function layerTimeLabel(tick: number, table: LayerTimeTable, zs: Float32Array): string {
  if (tick >= zs.length) return "error";
  if (table.times.length === 0) return "";
  const labelAt = (layer: number) =>
    layer < 0 || layer >= table.times.length ? "" : shortAndSplittedTime(table.times[layer]);
  if (table.values) {
    const target = zs[tick] - EPSILON;
    const index = lowerBound(table.values, target);
    if (index === table.values.length) {
      return lowerBound(zs, target) === zs.length ? "" : labelAt(tick);
    }
    return labelAt(index);
  }
  return labelAt(tick);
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

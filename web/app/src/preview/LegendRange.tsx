import type { ColorRange } from "@ares-slicer/wasm";
import { printf } from "./toolPositionFormat";

/**
 * Legend view type combo items in `view_type_items` order (`GCodeViewer.cpp:1077-1093`)
 * with their `get_view_type_string` labels (`GCodeViewer.cpp:66-101`) and the
 * decimals `render_legend` passes to `append_range` (`GCodeViewer.cpp:3911-3986`;
 * layer times pass `true`, i.e. 1), for the view types the engine's `Toolpaths.viewTypes`
 * offers; the others have no data source yet.
 */
export const VIEW_TYPE_ITEMS: { view: string; label: string; decimals?: number }[] = [
  { view: "Summary", label: "Summary" },
  { view: "FeatureType", label: "Line Type" },
  { view: "ColorPrint", label: "Filament" },
  { view: "Speed", label: "Speed", decimals: 0 },
  { view: "ActualSpeed", label: "Actual Speed", decimals: 0 },
  { view: "Acceleration", label: "Acceleration", decimals: 0 },
  { view: "Jerk", label: "Jerk", decimals: 1 },
  { view: "Height", label: "Layer Height", decimals: 2 },
  { view: "Width", label: "Line Width", decimals: 2 },
  { view: "VolumetricFlowRate", label: "Flow", decimals: 2 },
  { view: "ActualVolumetricFlowRate", label: "Actual Flow", decimals: 2 },
  { view: "LayerTimeLinear", label: "Layer Time", decimals: 1 },
  { view: "LayerTimeLogarithmic", label: "Layer Time (log)", decimals: 1 },
  { view: "FanSpeed", label: "Fan Speed", decimals: 0 },
  { view: "Temperature", label: "Temperature", decimals: 0 },
  { view: "PressureAdvance", label: "Pressure Advance", decimals: 3 },
];

export const VIEW_TYPE_TITLES: Record<string, string> = {
  Height: "Layer height (mm)",
  Width: "Line width (mm)",
  Speed: "Speed (mm/s)",
  ActualSpeed: "Actual Speed (mm/s)",
  Acceleration: "Acceleration (mm/s²)",
  Jerk: "Jerk (mm/s)",
  VolumetricFlowRate: "Volumetric flow rate (mm³/s)",
  ActualVolumetricFlowRate: "Actual volumetric flow rate (mm³/s)",
  LayerTimeLinear: "Layer Time",
  LayerTimeLogarithmic: "Layer Time (log)",
  FanSpeed: "Fan speed (%)",
  Temperature: "Temperature (℃)",
  PressureAdvance: "Pressure Advance",
};

export const css = ([r, g, b]: Iterable<number>) => `rgb(${r} ${g} ${b})`;

/**
 * `append_range` (`GCodeViewer.cpp:3293-3313`): one row per value from the top
 * palette color down, a single value with the first color, two values with
 * the last and first colors; each value as `%.*f`.
 */
export function RangeRows({ range, decimals }: { range: ColorRange; decimals: number }) {
  const { values, palette } = range;
  if (values.length === 0 || palette.length === 0) return null;
  const rows: [number, number][] = (
    values.length === 1
      ? [[0, values[0]]]
      : values.length === 2
        ? [
            [palette.length - 1, values[1]],
            [0, values[0]],
          ]
        : palette.map((_, i) => [i, values[i]] as [number, number]).reverse()
  ).filter((row): row is [number, number] => Number.isFinite(row[1]));
  if (rows.length === 0) return null;
  return (
    <ul className="legend-list legend-range">
      {rows.map(([color, value], index) => (
        <li key={index} className="legend-row">
          <span className="legend-swatch" style={{ background: css(palette[color]) }} />
          {printf(value, decimals)}
        </li>
      ))}
    </ul>
  );
}

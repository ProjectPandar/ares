/** `GCodeViewer::default_view_type_choices` (GCodeViewer.cpp:1264-1273): config names and labels. */
export const PREVIEW_VIEW_TYPE_CHOICES: readonly { value: string; label: string; view?: string }[] = [
  { value: "auto", label: "Automatic" },
  { value: "last", label: "Last used" },
  { value: "summary", label: "Summary", view: "Summary" },
  { value: "feature_type", label: "Line Type", view: "FeatureType" },
  { value: "color_print", label: "Filament", view: "ColorPrint" },
  { value: "speed", label: "Speed", view: "Speed" },
  { value: "actual_speed", label: "Actual Speed", view: "ActualSpeed" },
  { value: "acceleration", label: "Acceleration", view: "Acceleration" },
  { value: "jerk", label: "Jerk", view: "Jerk" },
  { value: "height", label: "Layer Height", view: "Height" },
  { value: "width", label: "Line Width", view: "Width" },
  { value: "volumetric_flow_rate", label: "Flow", view: "VolumetricFlowRate" },
  { value: "actual_volumetric_flow_rate", label: "Actual Flow", view: "ActualVolumetricFlowRate" },
  { value: "layer_time_linear", label: "Layer Time", view: "LayerTimeLinear" },
  { value: "layer_time_logarithmic", label: "Layer Time (log)", view: "LayerTimeLogarithmic" },
  { value: "fan_speed", label: "Fan Speed", view: "FanSpeed" },
  { value: "temperature", label: "Temperature", view: "Temperature" },
  { value: "pressure_advance", label: "Pressure Advance", view: "PressureAdvance" },
];

export function viewTypeForConfigName(name: string): string | undefined {
  return PREVIEW_VIEW_TYPE_CHOICES.find((choice) => choice.value === name)?.view;
}

export function configNameForViewType(view: string): string | undefined {
  return PREVIEW_VIEW_TYPE_CHOICES.find((choice) => choice.view === view)?.value;
}

/** `GCodeViewer::apply_default_view_type` (GCodeViewer.cpp:1286-1308). */
export function defaultPreviewView(
  preference: string,
  lastUsed: string,
  multiMaterial: boolean,
): { key: string; viewType: string } {
  if (preference === "last") return { key: "last", viewType: viewTypeForConfigName(lastUsed) ?? "FeatureType" };
  const fixed = viewTypeForConfigName(preference);
  if (fixed) return { key: preference, viewType: fixed };
  const key = multiMaterial ? "auto_multi_material" : "auto_single_material";
  return { key, viewType: multiMaterial ? "ColorPrint" : "FeatureType" };
}

/** Preferences of the 2.5.5 Preferences dialog stored in the browser's one `StoredConfig` (`persistence.ts`). */
export type AutoCalculateFlush = "all" | "color change" | "disabled";
export type ProjectLoadBehaviour = "load_all" | "ask_when_relevant" | "always_ask" | "load_geometry_only";
export type MouseDragAction = 0 | 1 | 2;

export interface PreferencesConfig {
  /** `auto_calculate_flush` (`AppConfig.cpp:536-538`). */
  autoCalculateFlush: AutoCalculateFlush;
  /** `auto_arrange` (`AppConfig.cpp:512-513`). */
  autoArrange: boolean;
  /** `project_load_behaviour` (`AppConfig.hpp:22-26`). */
  projectLoadBehaviour: ProjectLoadBehaviour;
  /** `enable_high_low_temp_mixed_printing` (`AppConfig.cpp:552-554`). */
  enableHighLowTempMixedPrinting: boolean;
  /** `enable_step_mesh_setting` (`AppConfig.cpp:699-706`), default true. */
  enableStepMeshSetting: boolean;
  /** `remember_printer_config` (`AppConfig.cpp:544-545`), default true. */
  rememberPrinterConfig: boolean;
  /** `group_filament_presets` (`AppConfig.cpp:548-550`): 0 All, 1 None, 2 By type, 3 By vendor. */
  groupFilamentPresets: "0" | "1" | "2" | "3";
  /** `preview_default_view_type` (`AppConfig.cpp:272-273`). */
  previewDefaultViewType: string;
  /** `preview_last_view_type`, written when the preview view type is picked. */
  previewLastViewType: string;
  /** `preview_dim_previous_layers` (`AppConfig.cpp:...`). */
  previewDimPreviousLayers: boolean;
  /** `preview_dim_previous_layers_brightness`, 0..99 percent. */
  previewDimPreviousLayersBrightness: number;
  /** `preview_translucent_filaments` (default true). */
  previewTranslucentFilaments: boolean;
  /** `camera_navigation_style` (Preferences.cpp:1922): 0 Default, 1 Touchpad. */
  cameraNavigationStyle: "0" | "1";
  /** `camera_orbit_mult` (Preferences.cpp:791-838): kept as the AppConfig string, clamped 0.05..2.0. */
  cameraOrbitMult: string;
  /** `zoom_to_mouse` (`AppConfig.cpp:360-361`). */
  zoomToMouse: boolean;
  /** `use_free_camera` (`AppConfig.cpp:268-269`). */
  useFreeCamera: boolean;
  /** `reverse_mouse_wheel_zoom` (`AppConfig.cpp:283-284`). */
  reverseMouseWheelZoom: boolean;
  /** MouseAction: 0 None, 1 Pan, 2 Rotation (GLCanvas3D.hpp:1313; AppConfig.cpp:274-281). */
  leftMouseDragAction: MouseDragAction;
  middleMouseDragAction: MouseDragAction;
  rightMouseDragAction: MouseDragAction;
}

/** `AppConfig::set_defaults` values (`AppConfig.cpp:512-538`). */
export const DEFAULT_PREFERENCES: PreferencesConfig = {
  autoCalculateFlush: "all",
  autoArrange: true,
  projectLoadBehaviour: "ask_when_relevant",
  enableHighLowTempMixedPrinting: false,
  enableStepMeshSetting: true,
  rememberPrinterConfig: true,
  groupFilamentPresets: "1",
  previewDefaultViewType: "auto",
  previewLastViewType: "",
  previewDimPreviousLayers: false,
  previewDimPreviousLayersBrightness: 40,
  previewTranslucentFilaments: true,
  cameraNavigationStyle: "0",
  cameraOrbitMult: "1.0",
  zoomToMouse: false,
  useFreeCamera: false,
  reverseMouseWheelZoom: false,
  leftMouseDragAction: 2,
  middleMouseDragAction: 1,
  rightMouseDragAction: 1,
};

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

/** Validates each present key so a record saved before a new preference keeps its other values. */
export function isPreferencesConfig(value: unknown): boolean {
  if (!isRecord(value)) return false;
  if (
    value.autoCalculateFlush !== undefined &&
    !["all", "color change", "disabled"].includes(value.autoCalculateFlush as string)
  )
    return false;
  if (value.autoArrange !== undefined && typeof value.autoArrange !== "boolean") return false;
  if (
    value.projectLoadBehaviour !== undefined &&
    !["load_all", "ask_when_relevant", "always_ask", "load_geometry_only"].includes(
      value.projectLoadBehaviour as string,
    )
  )
    return false;
  if (value.enableHighLowTempMixedPrinting !== undefined && typeof value.enableHighLowTempMixedPrinting !== "boolean")
    return false;
  if (value.enableStepMeshSetting !== undefined && typeof value.enableStepMeshSetting !== "boolean") return false;
  if (value.rememberPrinterConfig !== undefined && typeof value.rememberPrinterConfig !== "boolean") return false;
  if (value.groupFilamentPresets !== undefined && !["0", "1", "2", "3"].includes(value.groupFilamentPresets as string))
    return false;
  if (value.previewDefaultViewType !== undefined && typeof value.previewDefaultViewType !== "string") return false;
  if (value.previewLastViewType !== undefined && typeof value.previewLastViewType !== "string") return false;
  if (value.previewDimPreviousLayers !== undefined && typeof value.previewDimPreviousLayers !== "boolean") return false;
  if (
    value.previewDimPreviousLayersBrightness !== undefined &&
    (!Number.isInteger(value.previewDimPreviousLayersBrightness) ||
      (value.previewDimPreviousLayersBrightness as number) < 0 ||
      (value.previewDimPreviousLayersBrightness as number) > 99)
  )
    return false;
  if (value.previewTranslucentFilaments !== undefined && typeof value.previewTranslucentFilaments !== "boolean")
    return false;
  if (value.cameraNavigationStyle !== undefined && !["0", "1"].includes(value.cameraNavigationStyle as string))
    return false;
  if (value.cameraOrbitMult !== undefined) {
    if (typeof value.cameraOrbitMult !== "string") return false;
    const mult = Number(value.cameraOrbitMult);
    if (!Number.isFinite(mult) || mult < 0.05 || mult > 2) return false;
  }
  for (const key of ["zoomToMouse", "useFreeCamera", "reverseMouseWheelZoom"] as const)
    if (value[key] !== undefined && typeof value[key] !== "boolean") return false;
  for (const key of ["leftMouseDragAction", "middleMouseDragAction", "rightMouseDragAction"] as const)
    if (value[key] !== undefined && ![0, 1, 2].includes(value[key] as number)) return false;
  return true;
}

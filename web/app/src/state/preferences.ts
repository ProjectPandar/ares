/** Preferences of the 2.5.5 Preferences dialog stored in the browser's one `StoredConfig` (`persistence.ts`). */
export type AutoCalculateFlush = "all" | "color change" | "disabled";
export type ProjectLoadBehaviour = "load_all" | "ask_when_relevant" | "always_ask" | "load_geometry_only";
export type MouseDragAction = 0 | 1 | 2;
export type RealisticShadows = "off" | "static" | "orbit";

export interface PreferencesConfig {
  /** `keep_painting` ("Keep painted feature after mesh change", Preferences.cpp:2376-2377). */
  keepPainting: boolean;
  /** `auto_slice_after_change` (`AppConfig.cpp:143-147`), default false. */
  autoSliceAfterChange: boolean;
  /** `auto_slice_change_delay_seconds`, default 1 second; 0 slices immediately. */
  autoSliceChangeDelaySeconds: number;
  /** `remember_print_action` (`AppConfig.cpp:556-557`), default false. */
  rememberPrintAction: boolean;
  /** `max_recent_count` (`AppConfig.cpp:628-630`), default 18, clamped 0..999. */
  maxRecentCount: number;
  /** `recent_models` (`AppConfig.cpp:632-634`), default off. */
  recentModels: boolean;
  /** Indices of the tips already shown (hints.cereal). */
  shownTips: number[];
  /** show_hints (AppConfig.cpp:388). */
  showHints: boolean;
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
  /** `drc_bits` (`AppConfig.cpp:394-395`, `Preferences.cpp:1786-1795`): 0 lossless, 8..30 lossy. */
  drcBits: number;
  /** `no_warn_when_modified_gcodes` (`Plater.cpp:9590-9607`, `Preferences.cpp:1768`), default false. */
  noWarnWhenModifiedGcodes: boolean;
  /** `remember_printer_config` (`AppConfig.cpp:544-545`), default true. */
  rememberPrinterConfig: boolean;
  /** `group_filament_presets` (`AppConfig.cpp:548-550`): 0 All, 1 None, 2 By type, 3 By vendor. */
  groupFilamentPresets: "0" | "1" | "2" | "3";
  /** `preview_default_view_type` (`AppConfig.cpp:272-273`). */
  previewDefaultViewType: string;
  /** `preview_last_view_type`, written when the preview view type is picked. */
  previewLastViewType: string;
  /** `preview_dim_previous_layers` (`AppConfig.cpp:227-228`). */
  previewDimPreviousLayers: boolean;
  /** `preview_dim_previous_layers_brightness`, 0..99 percent. */
  previewDimPreviousLayersBrightness: number;
  /** `preview_translucent_filaments` (default true). */
  previewTranslucentFilaments: boolean;
  /** `opengl_phong_smooth_normals` (`Preferences.cpp:2007-2012`, default false). */
  smoothNormals: boolean;
  /** `opengl_realistic_phong` (`Preferences.cpp:2018-2022`, default true). */
  phongShading: boolean;
  /** `opengl_realistic_preview` (`Preferences.cpp:2025-2032`, default false). */
  realisticPreview: boolean;
  /** `opengl_realistic_gloss` (`Preferences.cpp:2055-2061`, default true). */
  realisticGloss: boolean;
  /** `opengl_realistic_shadows` (`Preferences.cpp:2033-2052`, default "off"). */
  shadows: RealisticShadows;
  /** `opengl_fxaa_enabled` (`Preferences.cpp:2072-2078`, default false). */
  fxaaEnabled: boolean;
  /** `opengl_phong_ssao` (`Preferences.cpp:2035-2040`, default false). */
  phongSsao: boolean;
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
  keepPainting: false,
  autoSliceAfterChange: false,
  autoSliceChangeDelaySeconds: 1,
  rememberPrintAction: false,
  maxRecentCount: 18,
  recentModels: false,
  shownTips: [],
  showHints: false,
  autoCalculateFlush: "all",
  autoArrange: true,
  projectLoadBehaviour: "ask_when_relevant",
  enableHighLowTempMixedPrinting: false,
  enableStepMeshSetting: true,
  drcBits: 0,
  noWarnWhenModifiedGcodes: false,
  rememberPrinterConfig: true,
  groupFilamentPresets: "1",
  previewDefaultViewType: "auto",
  previewLastViewType: "",
  previewDimPreviousLayers: false,
  previewDimPreviousLayersBrightness: 40,
  previewTranslucentFilaments: true,
  smoothNormals: false,
  phongShading: true,
  realisticPreview: false,
  realisticGloss: true,
  shadows: "off",
  fxaaEnabled: false,
  phongSsao: false,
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

const PREVIEW_VIEW_TYPES = new Set([
  "auto",
  "last",
  "summary",
  "feature_type",
  "color_print",
  "speed",
  "actual_speed",
  "acceleration",
  "jerk",
  "height",
  "width",
  "volumetric_flow_rate",
  "actual_volumetric_flow_rate",
  "layer_time_linear",
  "layer_time_logarithmic",
  "fan_speed",
  "temperature",
  "pressure_advance",
]);

/**
 * Returns only the valid preference keys, replacing an invalid value with that key's default. A single bad value
 * never invalidates the surrounding StoredConfig (unknown load behavior opens like Load All, unknown view type
 * like Automatic, per `determine_load_type` and `apply_default_view_type`).
 */
export function cleanPreferencesConfig(value: unknown): Partial<PreferencesConfig> {
  if (!isRecord(value)) return {};
  const clean: Partial<PreferencesConfig> = {};
  if ("autoCalculateFlush" in value)
    clean.autoCalculateFlush = ["all", "color change", "disabled"].includes(value.autoCalculateFlush as string)
      ? (value.autoCalculateFlush as AutoCalculateFlush)
      : DEFAULT_PREFERENCES.autoCalculateFlush;
  if ("keepPainting" in value && typeof value.keepPainting === "boolean") clean.keepPainting = value.keepPainting;
  if ("autoSliceAfterChange" in value && typeof value.autoSliceAfterChange === "boolean")
    clean.autoSliceAfterChange = value.autoSliceAfterChange;
  if ("rememberPrintAction" in value && typeof value.rememberPrintAction === "boolean")
    clean.rememberPrintAction = value.rememberPrintAction;
  if ("maxRecentCount" in value)
    clean.maxRecentCount =
      Number.isInteger(value.maxRecentCount) &&
      (value.maxRecentCount as number) >= 0 &&
      (value.maxRecentCount as number) <= 999
        ? (value.maxRecentCount as number)
        : DEFAULT_PREFERENCES.maxRecentCount;
  if ("recentModels" in value && typeof value.recentModels === "boolean") clean.recentModels = value.recentModels;
  if ("autoSliceChangeDelaySeconds" in value)
    clean.autoSliceChangeDelaySeconds =
      Number.isInteger(value.autoSliceChangeDelaySeconds) &&
      (value.autoSliceChangeDelaySeconds as number) >= 0 &&
      (value.autoSliceChangeDelaySeconds as number) <= 2_147_483
        ? (value.autoSliceChangeDelaySeconds as number)
        : DEFAULT_PREFERENCES.autoSliceChangeDelaySeconds;
  if ("autoArrange" in value && typeof value.autoArrange === "boolean") clean.autoArrange = value.autoArrange;
  if ("projectLoadBehaviour" in value)
    clean.projectLoadBehaviour = ["load_all", "ask_when_relevant", "always_ask", "load_geometry_only"].includes(
      value.projectLoadBehaviour as string,
    )
      ? (value.projectLoadBehaviour as ProjectLoadBehaviour)
      : "load_all";
  for (const key of [
    "enableHighLowTempMixedPrinting",
    "enableStepMeshSetting",
    "rememberPrinterConfig",
    "noWarnWhenModifiedGcodes",
  ] as const)
    if (key in value) {
      if (typeof value[key] === "boolean") clean[key] = value[key] as boolean;
    }
  if ("drcBits" in value) {
    const bits = value.drcBits;
    clean.drcBits =
      Number.isInteger(bits) && (bits === 0 || ((bits as number) >= 8 && (bits as number) <= 30))
        ? (bits as number)
        : DEFAULT_PREFERENCES.drcBits;
  }
  if ("groupFilamentPresets" in value)
    clean.groupFilamentPresets = ["0", "1", "2", "3"].includes(value.groupFilamentPresets as string)
      ? (value.groupFilamentPresets as PreferencesConfig["groupFilamentPresets"])
      : DEFAULT_PREFERENCES.groupFilamentPresets;
  if ("previewDefaultViewType" in value)
    clean.previewDefaultViewType =
      typeof value.previewDefaultViewType === "string" && PREVIEW_VIEW_TYPES.has(value.previewDefaultViewType)
        ? value.previewDefaultViewType
        : "auto";
  if ("previewLastViewType" in value && typeof value.previewLastViewType === "string")
    clean.previewLastViewType = value.previewLastViewType;
  for (const key of [
    "previewDimPreviousLayers",
    "previewTranslucentFilaments",
    "smoothNormals",
    "phongShading",
    "realisticPreview",
    "realisticGloss",
    "fxaaEnabled",
    "phongSsao",
    "zoomToMouse",
    "useFreeCamera",
    "reverseMouseWheelZoom",
  ] as const)
    if (key in value && typeof value[key] === "boolean") clean[key] = value[key] as boolean;
  if ("shadows" in value)
    clean.shadows = ["off", "static", "orbit"].includes(value.shadows as string)
      ? (value.shadows as RealisticShadows)
      : DEFAULT_PREFERENCES.shadows;
  if ("previewDimPreviousLayersBrightness" in value)
    clean.previewDimPreviousLayersBrightness =
      Number.isInteger(value.previewDimPreviousLayersBrightness) &&
      (value.previewDimPreviousLayersBrightness as number) >= 0 &&
      (value.previewDimPreviousLayersBrightness as number) <= 99
        ? (value.previewDimPreviousLayersBrightness as number)
        : DEFAULT_PREFERENCES.previewDimPreviousLayersBrightness;
  if ("cameraNavigationStyle" in value)
    clean.cameraNavigationStyle = ["0", "1"].includes(value.cameraNavigationStyle as string)
      ? (value.cameraNavigationStyle as "0" | "1")
      : DEFAULT_PREFERENCES.cameraNavigationStyle;
  if ("cameraOrbitMult" in value) {
    const mult = Number(value.cameraOrbitMult);
    clean.cameraOrbitMult =
      typeof value.cameraOrbitMult === "string" && Number.isFinite(mult) && mult >= 0.05 && mult <= 2
        ? value.cameraOrbitMult
        : DEFAULT_PREFERENCES.cameraOrbitMult;
  }
  for (const key of ["leftMouseDragAction", "middleMouseDragAction", "rightMouseDragAction"] as const)
    if (key in value)
      clean[key] = [0, 1, 2].includes(value[key] as number)
        ? (value[key] as MouseDragAction)
        : DEFAULT_PREFERENCES[key];
  if (Array.isArray(value.shownTips))
    clean.shownTips = value.shownTips.filter((tip): tip is number => Number.isInteger(tip) && (tip as number) >= 0);
  return clean;
}

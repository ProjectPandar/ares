/** Preferences of the 2.5.5 Preferences dialog stored in the browser's one `StoredConfig` (`persistence.ts`). */
export type AutoCalculateFlush = "all" | "color change" | "disabled";
export type ProjectLoadBehaviour = "load_all" | "ask_when_relevant" | "always_ask" | "load_geometry_only";

export interface PreferencesConfig {
  /** `auto_calculate_flush` (`AppConfig.cpp:536-538`). */
  autoCalculateFlush: AutoCalculateFlush;
  /** `auto_arrange` (`AppConfig.cpp:512-513`). */
  autoArrange: boolean;
  /** `project_load_behaviour` (`AppConfig.hpp:22-26`). */
  projectLoadBehaviour: ProjectLoadBehaviour;
  /** `enable_high_low_temp_mixed_printing` (`AppConfig.cpp:552-554`). */
  enableHighLowTempMixedPrinting: boolean;
  /** `preview_default_view_type` (`AppConfig.cpp:272-273`). */
  previewDefaultViewType: string;
  /** `preview_last_view_type`, written when the preview view type is picked. */
  previewLastViewType: string;
}

/** `AppConfig::set_defaults` values (`AppConfig.cpp:512-538`). */
export const DEFAULT_PREFERENCES: PreferencesConfig = {
  autoCalculateFlush: "all",
  autoArrange: true,
  projectLoadBehaviour: "ask_when_relevant",
  enableHighLowTempMixedPrinting: false,
  previewDefaultViewType: "auto",
  previewLastViewType: "",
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
  if (value.previewDefaultViewType !== undefined && typeof value.previewDefaultViewType !== "string") return false;
  if (value.previewLastViewType !== undefined && typeof value.previewLastViewType !== "string") return false;
  return true;
}

/** Preferences of the 2.5.5 Preferences dialog stored in the browser's one `StoredConfig` (`persistence.ts`). */
export type AutoCalculateFlush = "all" | "color change" | "disabled";

export interface PreferencesConfig {
  /** `auto_calculate_flush` (`AppConfig.cpp:536-538`). */
  autoCalculateFlush: AutoCalculateFlush;
  /** `auto_arrange` (`AppConfig.cpp:512-513`). */
  autoArrange: boolean;
}

/** `AppConfig::set_defaults` values (`AppConfig.cpp:512-538`). */
export const DEFAULT_PREFERENCES: PreferencesConfig = {
  autoCalculateFlush: "all",
  autoArrange: true,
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
  return true;
}

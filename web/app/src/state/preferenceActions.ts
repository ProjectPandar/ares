import { saveConfig, storedConfig } from "./persistence";
import { DEFAULT_PREFERENCES, type PreferencesConfig } from "./preferences";
import { useApp } from "./store";

/** The stored preferences merged over the AppConfig defaults. */
export function currentPreferences(): PreferencesConfig {
  return { ...DEFAULT_PREFERENCES, ...storedConfig.preferences };
}

/** Writes the shared `use_inches` value into `StoredConfig` (the key W38's tools read). */
export function setUseInches(useInches: boolean) {
  saveConfig({ useInches });
  useApp.setState({ useInches });
}

/** Writes one preference into `StoredConfig` and mirrors it for live UI reads. */
export function setPreference(patch: Partial<PreferencesConfig>) {
  const preferences = { ...currentPreferences(), ...patch };
  saveConfig({ preferences });
  useApp.setState({ preferences });
}

/** `determine_load_type` / `open_3mf_file` (Plater.cpp:18977-19040): the configured 3MF opening action. */
export function threeMfLoadAction(importing = true): "ask" | "project" | "geometry" {
  const setting = currentPreferences().projectLoadBehaviour;
  const effective =
    importing && setting === "ask_when_relevant" && Boolean(useApp.getState().scene?.objects.length)
      ? "always_ask"
      : setting;
  if (effective === "load_geometry_only") return "geometry";
  if (effective === "always_ask") return "ask";
  return "project";
}

import { saveConfig, storedConfig } from "./persistence";
import { DEFAULT_PREFERENCES, type PreferencesConfig } from "./preferences";
import { useApp } from "./store";

/** The stored preferences merged over the AppConfig defaults. */
export function currentPreferences(): PreferencesConfig {
  return { ...DEFAULT_PREFERENCES, ...storedConfig.preferences };
}

/** Writes one preference into `StoredConfig` and mirrors it for live UI reads. */
export function setPreference(patch: Partial<PreferencesConfig>) {
  const preferences = { ...currentPreferences(), ...patch };
  saveConfig({ preferences });
  useApp.setState({ preferences });
}

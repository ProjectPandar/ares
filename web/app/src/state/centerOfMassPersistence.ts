import { saveConfig, storedConfig } from "./persistence";

/** `AppConfig::show_center_of_mass`: default false (`AppConfig.cpp:427-428`). */
export function loadShowCenterOfMass(): boolean {
  return storedConfig.showCenterOfMass ?? storedConfig.show_center_of_mass ?? false;
}

/** Saves `show_center_of_mass` with the other AppConfig settings. */
export function saveShowCenterOfMass(show: boolean) {
  saveConfig({ showCenterOfMass: show, show_center_of_mass: show });
}

import type { OptionMap } from "@ares-slicer/wasm";
import { presetCatalog } from "./presetCatalog";
import { saveShowCenterOfMass } from "./centerOfMassPersistence";
import { overrideTokens } from "./presetSlice";
import type { AppState } from "./store";
import { useApp } from "./store";

/** `show_center_of_mass` (`AppConfig.cpp:427-428`), stored besides the other settings. */
export function toggleCenterOfMass() {
  const show = !useApp.getState().showCenterOfMass;
  saveShowCenterOfMass(show);
  useApp.setState({ showCenterOfMass: show });
}

if (typeof window !== "undefined") {
  window.addEventListener("ares:toggle-center-of-mass", () => toggleCenterOfMass());
}

function numbers(value: unknown): number[] {
  if (Array.isArray(value)) return value.flatMap(numbers);
  if (typeof value === "number") return [value];
  if (typeof value !== "string") return [];
  return value
    .split(",")
    .map((part) => Number(part.trim()))
    .filter((part) => Number.isFinite(part));
}

function firstNumber(value: unknown, fallback: number): number {
  const [first] = numbers(value);
  return first !== undefined && first > 0 ? first : fallback;
}

/**
 * `filament_density[0]` of each selected filament preset, with the sidebar's
 * unsaved edits applied; without a preset selection, the project's values
 * (`GLCanvas3D.cpp:1063-1067`, `Plater.cpp:21769`).
 */
export async function centerOfMassDensities({
  scene,
  presetSelection,
  overrides,
  processDraft,
}: Pick<AppState, "scene" | "presetSelection" | "overrides" | "processDraft">): Promise<number[]> {
  if (!scene) return [];
  let densities: number[];
  if (presetSelection) {
    const catalog = await presetCatalog();
    const values: OptionMap[] = await catalog.presetValues("filament", presetSelection.filaments, ["filament_density"]);
    densities = values.map((value) => firstNumber(value.filament_density, 0));
  } else {
    const stored = scene.settings?.filament?.filament_density;
    densities = numbers(stored);
  }
  const edits = presetSelection ? processDraft : overrides;
  if (edits.filament_density !== undefined) {
    const tokens = await overrideTokens({ filament_density: edits.filament_density });
    const changed = numbers(tokens.filament_density);
    if (changed.length > 0) densities = densities.map((density, index) => changed[index] ?? density);
  }
  return densities;
}

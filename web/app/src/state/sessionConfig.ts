import type { PlaterSession, ProjectSettings, Scene } from "@ares-slicer/wasm";
import { loadArrangeSettings } from "./arrange";
import { presetCatalog } from "./presetCatalog";
import { profileSliceRequest } from "./presetSlice";
import { invalidatedSlices, type PresetSelection, useApp } from "./store";

const appliedPrinters = new WeakMap<PlaterSession, string>();
/** Sessions whose applied bed hasn't reached the store yet (a stale answer or a scene refresh). */
const unshownBeds = new WeakSet<PlaterSession>();

function printerOf(settings: ProjectSettings | null | undefined): string {
  return String(settings?.printer?.printer_settings_id ?? settings?.project?.printer_settings_id ?? "");
}

/**
 * `Plater::on_config_change` for an open session: compose the selected presets and drafts once,
 * take over the settings, and refresh the scene only when a bed key changed.
 */
export async function applySessionConfig(
  plater: PlaterSession,
  scene: Scene,
  selection: PresetSelection,
  isCurrent: () => boolean,
): Promise<void> {
  const { profiles, request } = await profileSliceRequest(scene, selection, useApp.getState().processDraft);
  if (!isCurrent()) return;
  const catalog = await presetCatalog();
  const before = useApp.getState();
  const previousPrinter = appliedPrinters.get(plater) ?? printerOf(before.sessionSettings ?? scene.settings);
  const previousKey = before.arrange?.model.key;
  const bedChanged = await plater.applyConfigChange(catalog, profiles, request);
  if (bedChanged) unshownBeds.add(plater);
  if (!isCurrent()) return;
  appliedPrinters.set(plater, selection.printer);
  if (unshownBeds.has(plater)) {
    const refreshed = await plater.scene();
    if (!isCurrent()) return;
    const next: Scene = {
      ...refreshed,
      format: scene.format,
      settings: scene.format === "3mf" ? refreshed.settings : null,
    };
    useApp.setState(({ slice, currentPlate }) => ({
      scene: next,
      sessionSettings: refreshed.settings ?? null,
      currentPlate: Math.min(currentPlate, Math.max(0, refreshed.plates.length - 1)),
      ...invalidatedSlices(slice),
    }));
    unshownBeds.delete(plater);
  }
  const model = await plater.arrangeSettings();
  if (!isCurrent()) return;
  const keyChanged = before.arrange === null || model.key !== previousKey;
  if (selection.printer !== previousPrinter || keyChanged) await loadArrangeSettings(plater);
}

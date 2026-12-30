import type { PlaterSession, Scene } from "@ares-slicer/wasm";
import { presetCatalog } from "./presetCatalog";
import { profileSliceRequest } from "./presetSlice";
import type { ConfigOverrides } from "@ares-slicer/wasm";
import { invalidatedSlices, type PresetSelection, useApp } from "./store";

export type SessionConfigDeps = {
  processDraft: ConfigOverrides;
  printerDraft: ConfigOverrides;
  filamentDrafts: Record<string, ConfigOverrides>;
};

/**
 * `Plater::on_config_change` for an open session: compose the selected presets and drafts once,
 * take over the settings, and refresh the scene only when a bed key changed.
 */
export async function applySessionConfig(
  plater: PlaterSession,
  scene: Scene,
  selection: PresetSelection,
  isCurrent: () => boolean,
  deps?: SessionConfigDeps,
): Promise<Scene | null> {
  void deps?.printerDraft;
  void deps?.filamentDrafts;
  const { profiles, request } = await profileSliceRequest(
    scene,
    selection,
    deps?.processDraft ?? useApp.getState().processDraft,
  );
  if (!isCurrent()) return null;
  const catalog = await presetCatalog();
  const bedChanged = await plater.applyConfigChange(catalog, profiles, request);
  if (!isCurrent()) return null;
  if (!bedChanged) return scene;
  const refreshed = await plater.scene();
  if (!isCurrent()) return null;
  const next: Scene = {
    ...refreshed,
    format: scene.format,
    settings: scene.format === "3mf" ? refreshed.settings : null,
  };
  useApp.setState(({ slice, currentPlate }) => ({
    scene: next,
    currentPlate: Math.min(currentPlate, Math.max(0, refreshed.plates.length - 1)),
    ...invalidatedSlices(slice),
  }));
  return next;
}

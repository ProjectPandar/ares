import type { PublishedMaterialEntry } from "@ares-slicer/wasm";
import { captureExportPlatePictures } from "../viewport/plateCapture";
import { download } from "./gcodeExport";
import { projectStem } from "./fileNames";
import { filamentPicksCommitted } from "./filamentQueue";
import { presetCatalog } from "./presetCatalog";
import { overrideTokens, profileSliceRequest } from "./presetSlice";
import { useApp } from "./store";
import type { PresetSelection } from "./store";

// Stopgap until another branch supplies the presets of an opened project.
function selectionFromSettings(
  scene: NonNullable<ReturnType<typeof useApp.getState>["scene"]>,
): PresetSelection | null {
  const settings = scene.settings;
  if (!settings) return null;
  const first = (value: unknown) => (Array.isArray(value) ? String(value[0] ?? "") : String(value ?? ""));
  const printer = first(settings.printer.printer_settings_id ?? settings.project.printer_settings_id);
  const process = first(settings.process.print_settings_id ?? settings.project.print_settings_id);
  const filaments = settings.filament.filament_settings_id ?? settings.project.filament_settings_id;
  const names = Array.isArray(filaments) ? filaments.map(String) : [];
  return printer && process && names.length > 0 ? { printer, process, filaments: names } : null;
}

/** Window `Publish 3MF...` (`Plater.cpp:19816-19986`): downloads `<project>.published.3mf`. */
export async function exportPublishedProject(keys: readonly string[], entries: readonly PublishedMaterialEntry[]) {
  const state = useApp.getState();
  const { file, scene, plater, presetSelection } = state;
  if (!file || !scene || !plater) return false;
  const pictures = await captureExportPlatePictures("generic");
  await filamentPicksCommitted();
  const current = useApp.getState();
  if (current.file !== file || current.scene !== scene || current.plater !== plater) return false;
  let bytes: Uint8Array<ArrayBuffer>;
  const selection = presetSelection ?? selectionFromSettings(scene);
  if (selection) {
    const { profiles, request } = await profileSliceRequest(
      scene,
      selection,
      presetSelection ? current.processDraft : current.overrides,
    );
    bytes = await plater.exportPublished3mf(
      { catalog: await presetCatalog(), selection: profiles, options: request },
      keys,
      entries,
      pictures,
    );
  } else {
    bytes = await plater.exportPublished3mf(
      { overrides: await overrideTokens(current.overrides) },
      keys,
      entries,
      pictures,
    );
  }
  const after = useApp.getState();
  if (after.file !== file || after.plater !== plater) return false;
  download(bytes, `${projectStem(after.projectName ?? file.name, "Untitled")}.published.3mf`, "model/3mf");
  return true;
}

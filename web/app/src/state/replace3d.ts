import { applyRefreshed } from "./platerOps";
import { currentPreferences } from "./preferenceActions";
import { openStepImport } from "./importSession";
import { savedStepImportOptions } from "./stepImport";
import { errorText } from "./loadGeometry";
import { isStepFile, isThreeMfFile } from "./modelFiles";
import { keepPaintingAfterMeshChange } from "./persistence";
import { currentThreeMfRequest, GEOMETRY_PRESETS_REQUIRED } from "./threeMfImport";
import { slicer } from "./slicer";
import { useApp } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";
import { showNotice } from "./unsavedChanges";

async function readReplacement(file: File) {
  const bytes = new Uint8Array(await file.arrayBuffer());
  if (isStepFile(file.name)) {
    const options = currentPreferences().enableStepMeshSetting ? await openStepImport(file) : savedStepImportOptions();
    if (!options) return null;
    return slicer.readStepGeometry(bytes, file.name, options);
  }
  if (isThreeMfFile(file.name)) {
    const { catalogHandle, overrides, selection, currentCatalog } = await currentThreeMfRequest();
    if (!selection) throw new Error(GEOMETRY_PRESETS_REQUIRED);
    return slicer.readThreeMfGeometry(
      bytes,
      file.name,
      catalogHandle,
      selection,
      { seed: 0, overrides, placement: "none" },
      currentCatalog,
    );
  }
  return slicer.readModelFileGeometry(bytes, file.name);
}

/** `Plater::priv::replace_with_stl` (`Plater.cpp:11940-11985`, `:11829-11925`). */
export async function replace3dFile(object: number, volume: number, file: File) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return false;
  let handle: { handleId: number } | null;
  try {
    handle = await readReplacement(file);
  } catch (error) {
    useApp.setState({ loadError: errorText(error) });
    return false;
  }
  if (!handle) return false;
  takeSnapshot("Replace with 3D file");
  try {
    const result = await plater.replaceVolumeWithModelFile(
      object,
      volume,
      handle.handleId,
      file.name,
      keepPaintingAfterMeshChange(),
    );
    if (result.outcome === "tooManyVolumes") {
      await discardSnapshot();
      await showNotice("Error during replacement", "Unable to replace with more than one volume");
      return false;
    }
    if (!(await applyRefreshed(plater, result.layout, currentPlate))) {
      await discardSnapshot();
      return false;
    }
    return true;
  } catch (error) {
    await discardSnapshot();
    useApp.setState({ loadError: errorText(error) });
    return false;
  }
}

const REPLACE_ALL_STATUS_TEXT = {
  replaced: (name: string) => `✔ Replaced ${name}.`,
  skippedMissing: (name: string) => `✖ Skipped ${name}: file does not exist.`,
  skippedSameFile: (name: string) => `✖ Skipped ${name}: same file.`,
  skippedFailed: (name: string) => `✖ Skipped ${name}: failed to replace.`,
} as const;

/** Object menu More ▸ Replace all with 3D files (`Plater::priv::replace_all_with_stl`, `Plater.cpp:11988-12103`):
 * the browser chooses several files and matches them by source file name. */
export async function replaceAll3dFiles(
  targets: readonly { object: number; volume?: number }[],
  files: readonly File[],
) {
  const { plater, scene, currentPlate } = useApp.getState();
  if (!plater || !scene) return;
  const volumeMode = targets.length > 0 && targets.every((target) => target.volume !== undefined);
  const selected: [number, number][] = [];
  for (const target of targets) {
    const object = scene.objects.findIndex(({ id }) => id === target.object);
    if (object < 0) continue;
    if (volumeMode) {
      const volume = scene.objects[object].volumes.findIndex(({ id }) => id === target.volume);
      if (volume >= 0) selected.push([object, volume]);
    } else {
      for (let volume = 0; volume < scene.objects[object].volumes.length; volume += 1) {
        selected.push([object, volume]);
      }
    }
  }
  if (!selected.length || !files.length) return;
  const handles: { handleId: number; filename: string }[] = [];
  const failed: string[] = [];
  for (const file of files) {
    try {
      const handle = await readReplacement(file);
      if (handle) handles.push({ handleId: handle.handleId, filename: file.name });
      else failed.push(file.name);
    } catch (error) {
      failed.push(file.name);
      useApp.setState({ loadError: errorText(error) });
    }
  }
  if (useApp.getState().plater !== plater) return;
  takeSnapshot("Replace with 3D file");
  try {
    const result = await plater.replaceAllVolumesWithModelFiles(selected, handles, keepPaintingAfterMeshChange());
    if (!(await applyRefreshed(plater, result.layout, currentPlate))) {
      await discardSnapshot();
      return;
    }
    const statuses = result.statuses.map((status) =>
      status.outcome === "skippedMissing" && failed.includes(status.name)
        ? { ...status, outcome: "skippedFailed" as const }
        : status,
    );
    const lines = statuses.map((status) => REPLACE_ALL_STATUS_TEXT[status.outcome](status.name));
    await showNotice("Replaced volumes", `Replaced with 3D files:\n\n${lines.join("\n")}`);
  } catch (error) {
    await discardSnapshot();
    useApp.setState({ loadError: errorText(error) });
  }
}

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

import type { PlaterLayout } from "@ares-slicer/wasm";
import { applyRefreshed } from "./platerOps";
import { discardSnapshot, takeSnapshot } from "./undoRedo";
import { presetCatalog } from "./presetCatalog";
import { overrideTokens, presetEdits, profileSliceRequest } from "./presetSlice";
import { FROM_PROJECT } from "./projectPresets";
import { useApp } from "./store";

/** `ObjectList::copy_settings_to_clipboard` (`GUI_ObjectList.cpp:1398-1421`). */
export async function copyProcessSettings(object: number, volume?: number) {
  const plater = useApp.getState().plater;
  if (!plater) return false;
  return plater.copyProcessSettings(object, volume ?? null);
}

/** `ObjectList::paste_settings_into_list` (`GUI_ObjectList.cpp:1431-1494`): snapshot `Paste settings`. */
async function pasteProfiles() {
  const { scene, presetSelection, processDraft, overrides } = useApp.getState();
  if (!scene) return null;
  const catalog = await presetCatalog();
  if (presetSelection) return { catalog, ...(await profileSliceRequest(scene, presetSelection, processDraft)) };
  const edits = await presetEdits();
  return {
    catalog,
    profiles: FROM_PROJECT,
    request: {
      seed: 0,
      placement: "none" as const,
      overrides: await overrideTokens(overrides),
      ...(edits.length ? { preset_edits: edits } : {}),
    },
  };
}

export async function pasteProcessSettings(object: number, volume?: number) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return false;
  const profiles = await pasteProfiles();
  if (!profiles) return false;
  takeSnapshot("Paste settings");
  try {
    const result = await plater.pasteProcessSettings(
      object,
      volume ?? null,
      profiles.catalog,
      profiles.profiles,
      profiles.request,
    );
    if (!result.changed) {
      await discardSnapshot();
      return false;
    }
    if (!(await applyRefreshed(plater, result.layout as PlaterLayout, currentPlate))) {
      await discardSnapshot();
      return false;
    }
    return true;
  } catch (error) {
    await discardSnapshot();
    throw error;
  }
}

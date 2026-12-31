import type { PlaterLayout, ProcessSettingsClipboard } from "@ares-slicer/wasm";
import { applyRefreshed } from "./platerOps";
import { discardSnapshot, takeSnapshot } from "./undoRedo";
import { presetCatalog } from "./presetCatalog";
import { overrideTokens, presetEdits, profileSliceRequest } from "./presetSlice";
import { FROM_PROJECT } from "./projectPresets";
import { useApp } from "./store";

export interface ProcessSettingsTarget {
  object: number;
  volume?: number;
}

export function processSettingsKind(target: ProcessSettingsTarget): ProcessSettingsClipboard["kind"] {
  return target.volume === undefined ? "object" : "volume";
}

export function canPasteProcessSettings(targets: readonly ProcessSettingsTarget[]): boolean {
  const clipboard = useApp.getState().processSettingsClipboard;
  return !!clipboard && targets.length > 0 && clipboard.kind === processSettingsKind(targets[0]);
}

/** `ObjectList::copy_settings_to_clipboard` (`GUI_ObjectList.cpp:1398-1421`): no snapshot. */
export async function copyProcessSettings(targets: readonly ProcessSettingsTarget[]) {
  const plater = useApp.getState().plater;
  if (!plater || targets.length !== 1) return false;
  const clipboard = await plater.copyProcessSettings(targets[0].object, targets[0].volume ?? null);
  useApp.setState({ processSettingsClipboard: clipboard });
  return true;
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

export async function pasteProcessSettings(targets: readonly ProcessSettingsTarget[]) {
  const { plater, currentPlate, processSettingsClipboard } = useApp.getState();
  if (
    !plater ||
    !processSettingsClipboard ||
    targets.length === 0 ||
    processSettingsClipboard.kind !== processSettingsKind(targets[0])
  )
    return false;
  const profiles = await pasteProfiles();
  if (!profiles) return false;
  takeSnapshot("Paste settings");
  try {
    const result = await plater.pasteProcessSettings(
      targets.map(({ object, volume }) => [object, volume ?? null] as const),
      processSettingsClipboard,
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

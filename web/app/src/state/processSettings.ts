import type { PlaterLayout } from "@ares-slicer/wasm";
import { applyRefreshed } from "./platerOps";
import { discardSnapshot, takeSnapshot } from "./undoRedo";
import { useApp } from "./store";

/** `ObjectList::copy_settings_to_clipboard` (`GUI_ObjectList.cpp:1398-1421`). */
export async function copyProcessSettings(object: number, volume?: number) {
  const plater = useApp.getState().plater;
  if (!plater) return false;
  return plater.copyProcessSettings(object, volume ?? null);
}

/** `ObjectList::paste_settings_into_list` (`GUI_ObjectList.cpp:1431-1494`): snapshot `Paste settings`. */
export async function pasteProcessSettings(object: number, volume?: number) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return false;
  takeSnapshot("Paste settings");
  try {
    const layout = await plater.pasteProcessSettings(object, volume ?? null);
    if (!(await applyRefreshed(plater, layout as PlaterLayout, currentPlate))) {
      await discardSnapshot();
      return false;
    }
    return true;
  } catch (error) {
    await discardSnapshot();
    throw error;
  }
}

import type { PresetSaveOptions } from "@ares-slicer/wasm";
import { deleteSavedPreset, publishPreset } from "./presetCatalog";
import { overrideTokens } from "./presetSlice";
import { useApp } from "./store";

/** Saves the printer draft as a user preset and clears the draft once committed. */
export async function savePrinterAs(source: string, name: string, options: PresetSaveOptions = {}) {
  const { printerDraft } = useApp.getState();
  await publishPreset(
    "machine",
    source,
    name,
    await overrideTokens(printerDraft),
    () => {
      const current = useApp.getState();
      if (current.presetSelection?.printer !== source || current.printerDraft !== printerDraft) {
        throw new Error("The printer selection or edits changed. Try again.");
      }
      useApp.setState({ printerDraft: {} });
    },
    options,
  );
}

/** Deletes a user printer preset and drops edits left for it. */
export async function deletePrinterPreset(name: string) {
  await deleteSavedPreset("machine", name);
  if (useApp.getState().presetSelection?.printer === name) useApp.setState({ printerDraft: {} });
}

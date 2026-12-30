import type { PresetSaveOptions } from "@ares-slicer/wasm";
import { importedNames, deleteSavedPreset, publishPreset } from "./presetCatalog";
import { overrideTokens } from "./presetSlice";
import { saveSelection } from "./presetPersistence";
import { selectPrinter } from "./presets";
import { useApp } from "./store";

/** Saves the printer draft as a user preset and selects the saved preset, remembering the selection. */
export async function savePrinterAs(source: string, name: string, options: PresetSaveOptions = {}) {
  const { printerDraft } = useApp.getState();
  const current = () => {
    const state = useApp.getState();
    return state.presetSelection?.printer === source && state.printerDraft === printerDraft;
  };
  await publishPreset(
    "machine",
    source,
    name,
    await overrideTokens(printerDraft),
    () => {
      if (!current()) throw new Error("The printer selection or edits changed. Try again.");
    },
    options,
  );
  if (!current()) return;
  const selection = useApp.getState().presetSelection;
  if (!selection) return;
  const next = { ...selection, printer: name };
  saveSelection(next);
  await selectPrinter(name);
  if (useApp.getState().presetSelection?.printer === name) useApp.setState({ printerDraft: {} });
}

/** Deletes a user printer preset and selects the next visible printer, else the one before it. */
export async function deletePrinterPreset(name: string) {
  const state = useApp.getState();
  if (state.presetSelection?.printer !== name) {
    await deleteSavedPreset("machine", name);
    return;
  }
  const names = [
    ...new Set([
      ...importedNames(state.presetImports, "machine"),
      ...state.systemPrinters.map((printer) => printer.name),
    ]),
  ];
  const index = names.indexOf(name);
  const replacement = index >= 0 ? (names[index + 1] ?? names[index - 1]) : undefined;
  await deleteSavedPreset("machine", name);
  await selectPrinter(replacement ?? null, undefined, true);
  if (useApp.getState().presetSelection?.printer === name) useApp.setState({ printerDraft: {} });
}

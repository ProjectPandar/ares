import type { ConfigOverrides, PresetSaveOptions } from "@ares-slicer/wasm";
import { deleteSavedPreset, presetCatalog, publishPreset } from "./presetCatalog";
import { storedConfig } from "./persistence";
import { rememberedSelection } from "./presetPersistence";
import { confirmPrinterLeave } from "./presetSwitch";
import { overrideTokens } from "./presetSlice";
import { saveSelection, selectPrinterAfterDelete, updateCompatible } from "./presets";
import { updatePrinterPanel } from "./printer";
import { useApp } from "./store";

/** Saves the printer draft as a user preset; the selection name changes, nothing else (`Tab::save_preset`). */
export async function savePrinterAs(
  source: string,
  name: string,
  options: PresetSaveOptions = {},
  edits?: ConfigOverrides,
) {
  const { printerDraft } = useApp.getState();
  const draft = edits ?? printerDraft;
  const current = () => {
    const state = useApp.getState();
    return state.presetSelection?.printer === source && (edits !== undefined || state.printerDraft === printerDraft);
  };
  await publishPreset(
    "machine",
    source,
    name,
    await overrideTokens(draft),
    () => {
      if (!current()) throw new Error("The printer selection or edits changed. Try again.");
    },
    options,
  );
  if (!current()) return;
  const selection = useApp.getState().presetSelection;
  if (!selection) return;
  // Tab::save_preset does not reload the tab: printerBase stays the source printer's base, even for detach.
  const next = { ...selection, printer: name };
  useApp.setState({ presetSelection: next, printerDraft: {} });
  saveSelection(next);
  await updatePrinterPanel();
  await updateCompatible(undefined, () => true, "never");
}

export interface AttachedPreset {
  kind: "process" | "filament";
  name: string;
}

/** Deletes a user printer preset, its attached user presets in the given order, and selects the replacement. */
export async function deletePrinterPreset(name: string, attached: AttachedPreset[]) {
  const state = useApp.getState();
  if (state.presetSelection?.printer !== name) {
    await deleteSavedPreset("machine", name);
    return;
  }
  const catalog = await presetCatalog();
  const replacement = await catalog.presetDeleteReplacement("machine", name, [...state.installedFilaments]);
  const remembered = rememberedSelection(replacement ? storedConfig.printers[replacement] : undefined);
  const process = replacement
    ? ((await catalog.compatiblePrint(replacement, remembered.process).catch(() => null)) ?? undefined)
    : undefined;
  const leave = replacement
    ? await confirmPrinterLeave(replacement, process, remembered.filaments, false)
    : { allowed: true, processDraft: {}, filamentDrafts: {} };
  if (!leave.allowed) return;
  await deleteSavedPreset("machine", name);
  for (const entry of attached) {
    await deleteSavedPreset(entry.kind, entry.name);
  }
  await selectPrinterAfterDelete(replacement);
  if (replacement && (Object.keys(leave.processDraft).length > 0 || Object.keys(leave.filamentDrafts).length > 0)) {
    useApp.setState({ processDraft: leave.processDraft, filamentDrafts: leave.filamentDrafts });
    await updateCompatible();
  }
}

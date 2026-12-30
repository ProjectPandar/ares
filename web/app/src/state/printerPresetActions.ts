import type { PresetSaveOptions } from "@ares-slicer/wasm";
import { deleteSavedPreset, presetCatalog, publishPreset } from "./presetCatalog";
import { mayReplaceProcess } from "./processDraft";
import { overrideTokens } from "./presetSlice";
import { saveSelection, selectPrinterAfterDelete, updateCompatible } from "./presets";
import { updatePrinterPanel } from "./printer";
import { useApp } from "./store";

/** Saves the printer draft as a user preset; the selection name changes, nothing else (`Tab::save_preset`). */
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

/** `PresetCollection::get_user_presets_for_printer`: one core call, user presets only. */
export async function printerAttachedPresets(printer: string): Promise<{
  entries: AttachedPreset[];
  processes: number;
  filaments: number;
}> {
  const catalog = await presetCatalog();
  const entries = await catalog.presetUserPresetsForPrinter(printer);
  return {
    entries,
    processes: entries.filter((entry) => entry.kind === "process").length,
    filaments: entries.filter((entry) => entry.kind === "filament").length,
  };
}

/** Deletes a user printer preset, its attached user presets and selects the core's replacement. */
export async function deletePrinterPreset(name: string, attached?: AttachedPreset[]) {
  const state = useApp.getState();
  if (state.presetSelection?.printer !== name) {
    await deleteSavedPreset("machine", name);
    return;
  }
  const catalog = await presetCatalog();
  const replacement = await catalog.presetDeleteReplacement("machine", name, [...state.installedFilaments]);
  let entries = attached;
  if (!entries) {
    const info = await catalog.presetInfo("machine", name).catch(() => null);
    entries = info && !info.system && info.base === name ? (await printerAttachedPresets(name)).entries : [];
  }
  if (!(await mayReplaceProcess(undefined))) return;
  await deleteSavedPreset("machine", name);
  const remaining = [...entries];
  const parents = new Map<string, string>();
  for (const entry of remaining) {
    const info = await catalog.presetInfo(entry.kind, entry.name).catch(() => null);
    if (info?.inherits) parents.set(`${entry.kind}:${entry.name}`, info.inherits);
  }
  while (remaining.length > 0) {
    let index = remaining.findIndex(
      (entry) =>
        !remaining.some(
          (other) =>
            other.kind === entry.kind &&
            other.name !== entry.name &&
            parents.get(`${other.kind}:${other.name}`) === entry.name,
        ),
    );
    if (index < 0) index = 0;
    const [entry] = remaining.splice(index, 1);
    await deleteSavedPreset(entry.kind, entry.name);
  }
  await selectPrinterAfterDelete(replacement);
}

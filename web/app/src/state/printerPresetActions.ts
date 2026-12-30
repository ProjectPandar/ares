import type { PresetSaveOptions } from "@ares-slicer/wasm";
import { deleteSavedPreset, importedNames, presetCatalog, publishPreset } from "./presetCatalog";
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

interface AttachedPreset {
  kind: "process" | "filament";
  name: string;
}

/** `PresetCollection::get_user_presets_for_printer`: user presets made for this printer only. */
export async function printerAttachedPresets(printer: string): Promise<{
  entries: AttachedPreset[];
  processes: number;
  filaments: number;
}> {
  const state = useApp.getState();
  const catalog = await presetCatalog();
  const entries: AttachedPreset[] = [];
  let processes = 0;
  let filaments = 0;
  for (const kind of ["process", "filament"] as const) {
    const imported = [...importedNames(state.presetImports, kind)];
    const direct = new Set<string>();
    for (const name of imported) {
      const config = await catalog.presetConfig(kind, name).catch(() => null);
      const raw = config?.compatible_printers;
      const list = Array.isArray(raw)
        ? raw.map(String)
        : typeof raw === "string" && raw
          ? raw
              .split(/[;,]/)
              .map((entry) => entry.trim())
              .filter(Boolean)
          : [];
      if (list.length > 0 && list.every((entry) => entry === printer)) direct.add(name);
    }
    let changed = true;
    while (changed) {
      changed = false;
      for (const name of imported) {
        if (direct.has(name)) continue;
        const info = await catalog.presetInfo(kind, name).catch(() => null);
        if (info && info.inherits && direct.delete(info.inherits)) changed = true;
      }
    }
    for (const name of direct) {
      entries.push({ kind, name });
      if (kind === "process") processes += 1;
      else filaments += 1;
    }
  }
  return { entries, processes, filaments };
}

/** Deletes a user printer preset, its attached user presets and selects the core's replacement. */
export async function deletePrinterPreset(name: string) {
  const state = useApp.getState();
  if (state.presetSelection?.printer !== name) {
    await deleteSavedPreset("machine", name);
    return;
  }
  const catalog = await presetCatalog();
  const replacement = await catalog.presetDeleteReplacement("machine", name, [...state.installedFilaments]);
  const info = await catalog.presetInfo("machine", name).catch(() => null);
  const attached = info && info.base === name ? await printerAttachedPresets(name) : null;
  if (!(await mayReplaceProcess(undefined))) return;
  await deleteSavedPreset("machine", name);
  for (const attachedPreset of attached?.entries ?? []) {
    await deleteSavedPreset(attachedPreset.kind, attachedPreset.name);
  }
  await selectPrinterAfterDelete(replacement);
}

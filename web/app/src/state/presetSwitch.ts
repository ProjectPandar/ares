import type { ConfigOverrides, PresetKind } from "@ares-slicer/wasm";
import { presetNameContext, presetSaveContext } from "../sidebar/presetSaveContext";
import { publishPreset, presetCatalog } from "./presetCatalog";
import { overrideTokens } from "./presetSlice";
import {
  askUnsavedPresetDialog,
  buildPresetSection,
  currentFilamentDraft,
  overridesFromConfig,
  transferSelected,
  withoutFilamentDraft,
  type UnsavedDialogResult,
} from "./unsavedChanges";
import { useApp } from "./store";

interface LeaveResult {
  action: "none" | "cancel" | "transfer" | "discard" | "save";
  overrides?: ConfigOverrides;
}

export async function savePresetWithEdits(kind: PresetKind, source: string, name: string, overrides: ConfigOverrides) {
  const catalog = await presetCatalog();
  const check = await catalog.presetCheckName(kind, name, source, presetNameContext());
  const context = presetSaveContext();
  await publishPreset(kind, source, name, await overrideTokens(overrides), () => {}, {
    overwrite: check.overwrite,
    save_to_project: check.project_embedded,
    active_printer: context.printer,
    active_process: context.process,
    installed_filaments: context.installed,
  });
}

async function askPresetLeave(
  kind: PresetKind,
  source: string,
  edits: ConfigOverrides,
  destination: string | null,
  oldPrinter: string | null,
  newPrinter: string | null,
): Promise<LeaveResult> {
  const section = await buildPresetSection({ kind, source, edits, destination, oldPrinter, newPrinter });
  if (!section) return { action: "none" };
  const catalog = await presetCatalog();
  const header = await catalog.unsavedHeader(source, section.transferable);
  const result: UnsavedDialogResult = await askUnsavedPresetDialog({
    title: "Transfer or discard changes",
    header,
    sections: [section],
    actions: section.transferable ? ["transfer", "discard", "save"] : ["discard", "save"],
    onSave: async (selectedMap, names) => {
      const selected = selectedMap[section.id] ?? [];
      const saved = await catalog.presetSavedConfig(kind, source, section.edits, selected);
      const overrides = await overridesFromConfig(kind, source, saved);
      await savePresetWithEdits(kind, source, names[section.id] ?? source, overrides);
    },
  });
  if (result.action === "cancel") return { action: "cancel" };
  const selected = result.selected[section.id] ?? [];
  if (result.action === "transfer") {
    const moved = await transferSelected(
      kind,
      source,
      section.edits,
      destination ?? source,
      selected,
      oldPrinter,
      newPrinter,
    );
    return { action: "transfer", overrides: moved.overrides };
  }
  return { action: result.action === "save" ? "save" : "discard" };
}

async function processCompatibleWith(
  catalog: Awaited<ReturnType<typeof presetCatalog>>,
  printer: string,
  name: string,
) {
  try {
    return (await catalog.filterCompatible(printer)).processes.includes(name);
  } catch {
    return true;
  }
}

async function filamentCompatibleWithProcess(
  catalog: Awaited<ReturnType<typeof presetCatalog>>,
  printer: string,
  process: string,
  name: string,
) {
  try {
    return (await catalog.filterCompatible(printer, process)).filaments.includes(name);
  } catch {
    return true;
  }
}

async function filamentCompatibleWithPrinter(
  catalog: Awaited<ReturnType<typeof presetCatalog>>,
  printer: string,
  name: string,
) {
  try {
    return (await catalog.filterCompatible(printer)).filaments.includes(name);
  } catch {
    return true;
  }
}

async function targetFilamentAfter(
  catalog: Awaited<ReturnType<typeof presetCatalog>>,
  printer: string,
  process: string | undefined,
  base: readonly string[],
  source: string,
) {
  const slot = base.indexOf(source);
  if (slot < 0) return source;
  try {
    const selected = await catalog.selectCompatibleFilaments(
      printer,
      process,
      [...base],
      [...useApp.getState().installedFilaments],
    );
    return selected[slot] ?? source;
  } catch {
    return source;
  }
}

export async function confirmProcessLeave(nextProcess: string): Promise<{
  allowed: boolean;
  processDraft: ConfigOverrides;
  filamentDrafts: Record<string, ConfigOverrides>;
}> {
  const state = useApp.getState();
  const selection = state.presetSelection;
  if (!selection) return { allowed: true, processDraft: state.processDraft, filamentDrafts: state.filamentDrafts };
  const catalog = await presetCatalog();
  let processDraft = state.processDraft;
  let filamentDrafts = state.filamentDrafts;
  if (Object.keys(processDraft).length > 0) {
    const result = await askPresetLeave(
      "process",
      selection.process ?? "",
      processDraft,
      nextProcess,
      selection.printer ?? null,
      null,
    );
    if (result.action === "cancel") return { allowed: false, processDraft, filamentDrafts };
    processDraft = result.action === "transfer" ? (result.overrides ?? {}) : {};
  }
  const active = currentFilamentDraft({ ...state, filamentDrafts });
  if (active) {
    const [source, edits] = active;
    const compatible = await filamentCompatibleWithProcess(catalog, selection.printer ?? "", nextProcess, source);
    const destination = compatible
      ? source
      : await targetFilamentAfter(catalog, selection.printer ?? "", nextProcess, selection.filaments, source);
    const result = await askPresetLeave("filament", source, edits, destination, selection.printer ?? null, null);
    if (result.action === "cancel") {
      if (!compatible) return { allowed: false, processDraft, filamentDrafts };
    } else if (result.action === "transfer") {
      filamentDrafts = { [destination]: result.overrides ?? {} };
    } else {
      filamentDrafts = withoutFilamentDraft(filamentDrafts, source);
    }
  }
  return { allowed: true, processDraft, filamentDrafts };
}

export async function confirmFilamentSwitch(
  source: string,
  edits: ConfigOverrides,
  destination: string,
): Promise<{ allowed: boolean; filamentDrafts: Record<string, ConfigOverrides> }> {
  const state = useApp.getState();
  const result = await askPresetLeave("filament", source, edits, destination, null, null);
  if (result.action === "cancel") return { allowed: false, filamentDrafts: state.filamentDrafts };
  if (result.action === "transfer") {
    return { allowed: true, filamentDrafts: { [destination]: result.overrides ?? {} } };
  }
  return { allowed: true, filamentDrafts: withoutFilamentDraft(state.filamentDrafts, source) };
}

export async function confirmPrinterLeave(
  newPrinter: string,
  targetProcess: string | undefined,
  rememberedFilaments: readonly string[] | undefined,
): Promise<{
  allowed: boolean;
  processDraft: ConfigOverrides;
  filamentDrafts: Record<string, ConfigOverrides>;
}> {
  const state = useApp.getState();
  const selection = state.presetSelection;
  if (!selection) return { allowed: true, processDraft: state.processDraft, filamentDrafts: state.filamentDrafts };
  const catalog = await presetCatalog();
  let processDraft = state.processDraft;
  let filamentDrafts = state.filamentDrafts;
  const oldPrinter = selection.printer ?? null;
  if (Object.keys(processDraft).length > 0) {
    const compatible = await processCompatibleWith(catalog, newPrinter, selection.process ?? "");
    const destination = targetProcess ?? selection.process ?? "";
    const result = await askPresetLeave(
      "process",
      selection.process ?? "",
      processDraft,
      destination,
      oldPrinter,
      newPrinter,
    );
    if (result.action === "cancel") {
      if (!compatible) return { allowed: false, processDraft, filamentDrafts };
    } else if (result.action === "transfer") {
      processDraft = result.overrides ?? {};
    } else {
      processDraft = {};
    }
  }
  const active = currentFilamentDraft({ ...state, filamentDrafts });
  if (active) {
    const [source, edits] = active;
    const compatible = await filamentCompatibleWithPrinter(catalog, newPrinter, source);
    const base = rememberedFilaments && rememberedFilaments.length > 0 ? rememberedFilaments : selection.filaments;
    const destination = compatible
      ? source
      : await targetFilamentAfter(catalog, newPrinter, targetProcess, base, source);
    const result = await askPresetLeave("filament", source, edits, destination, oldPrinter, newPrinter);
    if (result.action === "cancel") {
      if (!compatible) return { allowed: false, processDraft, filamentDrafts };
    } else if (result.action === "transfer") {
      filamentDrafts = { [destination]: result.overrides ?? {} };
    } else {
      filamentDrafts = withoutFilamentDraft(filamentDrafts, source);
    }
  }
  return { allowed: true, processDraft, filamentDrafts };
}

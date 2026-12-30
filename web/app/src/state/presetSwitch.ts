import type { ConfigOverrides, PresetKind } from "@ares-slicer/wasm";
import { presetNameContext, presetSaveContext } from "../sidebar/presetSaveContext";
import { publishPreset, presetCatalog } from "./presetCatalog";
import { saveFilamentPreset, saveProcessAs } from "./presets";
import { overrideTokens } from "./presetSlice";
import {
  askUnsavedPresetDialog,
  buildPresetSection,
  currentFilamentDraft,
  overridesFromConfig,
  transferSelected,
  withoutFilamentDraft,
  type UnsavedDialogResult,
  type UnsavedSection,
} from "./unsavedChanges";
import { useApp } from "./store";

interface LeaveResult {
  action: "none" | "cancel" | "transfer" | "discard" | "save";
  overrides?: ConfigOverrides;
}

type SwitchKind = "own" | "process" | "printer";

async function persistEditedPreset(
  kind: PresetKind,
  source: string,
  name: string,
  overrides: ConfigOverrides,
  overwrite?: boolean,
  detach?: boolean,
  saveToProject?: boolean,
) {
  const catalog = await presetCatalog();
  const check = await catalog.presetCheckName(kind, name, source, presetNameContext());
  const context = presetSaveContext();
  const options = {
    overwrite: overwrite ?? check.overwrite,
    detach,
    save_to_project: saveToProject ?? check.project_embedded,
    active_printer: context.printer,
    active_process: context.process,
    installed_filaments: context.installed,
  };
  if (kind === "process") {
    await saveProcessAs(source, name, options, overrides);
  } else if (kind === "filament") {
    const slot = Math.max(0, useApp.getState().presetSelection?.filaments.indexOf(source) ?? 0);
    await saveFilamentPreset(source, name, slot, options, overrides);
  } else {
    await publishPreset(kind, source, name, await overrideTokens(overrides), () => {}, options);
  }
}

async function askPresetLeave(
  kind: PresetKind,
  source: string,
  edits: ConfigOverrides,
  destination: string | null,
  switchKind: SwitchKind,
  oldPrinter: string | null,
  newPrinter: string | null,
): Promise<LeaveResult> {
  const section: UnsavedSection | null = await buildPresetSection({
    kind,
    source,
    edits,
    destination,
    switchKind,
    oldPrinter,
    newPrinter,
  });
  if (!section) return { action: "none" };
  const catalog = await presetCatalog();
  const header = await catalog.unsavedHeader(source, section.transferable);
  const result: UnsavedDialogResult = await askUnsavedPresetDialog({
    title: "Transfer or discard changes",
    header,
    sections: [section],
    actions: section.transferable ? ["transfer", "discard", "save"] : ["discard", "save"],
    onSave: async (selectedMap, names, options) => {
      const selected = selectedMap[section.id] ?? [];
      const saved = await catalog.presetSavedConfig(kind, source, section.edits, selected);
      const overrides = await overridesFromConfig(kind, source, saved);
      const choice = options?.[section.id];
      await persistEditedPreset(
        kind,
        source,
        names[section.id] ?? source,
        overrides,
        choice?.overwrite,
        choice?.detach,
        choice?.save_to_project,
      );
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
      switchKind,
      oldPrinter,
      newPrinter,
    );
    return { action: "transfer", overrides: moved.overrides };
  }
  return { action: result.action === "save" ? "save" : "discard" };
}

async function filamentCompatibleWithProcess(
  catalog: Awaited<ReturnType<typeof presetCatalog>>,
  printer: string,
  process: string,
  name: string,
) {
  return (await catalog.filterCompatible(printer, process)).filaments.includes(name);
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
  const selected = await catalog.selectCompatibleFilaments(
    printer,
    process,
    [...base],
    [...useApp.getState().installedFilaments],
  );
  return selected[slot] ?? source;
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
      "own",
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
    const result = await askPresetLeave(
      "filament",
      source,
      edits,
      destination,
      "process",
      selection.printer ?? null,
      null,
    );
    if (result.action === "cancel") {
      if (!compatible) return { allowed: false, processDraft, filamentDrafts };
    } else if (result.action === "transfer") {
      filamentDrafts = {
        ...withoutFilamentDraft(useApp.getState().filamentDrafts, source),
        [destination]: result.overrides ?? {},
      };
    } else {
      filamentDrafts = withoutFilamentDraft(useApp.getState().filamentDrafts, source);
    }
  }
  return { allowed: true, processDraft, filamentDrafts };
}

/** Dependent filament question when a process is deleted and `nextProcess` is the replacement. */
export async function confirmProcessDependentLeave(nextProcess: string): Promise<{
  allowed: boolean;
  filamentDrafts: Record<string, ConfigOverrides>;
}> {
  const state = useApp.getState();
  const selection = state.presetSelection;
  let filamentDrafts = state.filamentDrafts;
  if (!selection) return { allowed: true, filamentDrafts };
  const catalog = await presetCatalog();
  const active = currentFilamentDraft(state);
  if (!active) return { allowed: true, filamentDrafts };
  const [source, edits] = active;
  const compatible = await filamentCompatibleWithProcess(catalog, selection.printer ?? "", nextProcess, source);
  const destination = compatible
    ? source
    : await targetFilamentAfter(catalog, selection.printer ?? "", nextProcess, selection.filaments, source);
  const result = await askPresetLeave(
    "filament",
    source,
    edits,
    destination,
    "process",
    selection.printer ?? null,
    null,
  );
  if (result.action === "cancel") return { allowed: compatible, filamentDrafts };
  if (result.action === "transfer") {
    filamentDrafts = {
      ...withoutFilamentDraft(useApp.getState().filamentDrafts, source),
      [destination]: result.overrides ?? {},
    };
  } else {
    filamentDrafts = withoutFilamentDraft(useApp.getState().filamentDrafts, source);
  }
  return { allowed: true, filamentDrafts };
}

export async function confirmFilamentSwitch(
  source: string,
  edits: ConfigOverrides,
  destination: string,
): Promise<{ allowed: boolean; filamentDrafts: Record<string, ConfigOverrides> }> {
  const result = await askPresetLeave("filament", source, edits, destination, "own", null, null);
  if (result.action === "cancel") return { allowed: false, filamentDrafts: useApp.getState().filamentDrafts };
  if (result.action === "transfer") {
    return {
      allowed: true,
      filamentDrafts: { ...useApp.getState().filamentDrafts, [destination]: result.overrides ?? {} },
    };
  }
  return { allowed: true, filamentDrafts: withoutFilamentDraft(useApp.getState().filamentDrafts, source) };
}

export async function confirmPrinterLeave(
  newPrinter: string | null,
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
  const destinationProcess = newPrinter === null ? null : (targetProcess ?? selection.process ?? null);
  const switchKind: SwitchKind = newPrinter === null ? "own" : "printer";
  if (Object.keys(processDraft).length > 0) {
    const result = await askPresetLeave(
      "process",
      selection.process ?? "",
      processDraft,
      destinationProcess,
      switchKind,
      oldPrinter,
      newPrinter,
    );
    if (result.action === "cancel") return { allowed: false, processDraft, filamentDrafts };
    processDraft = result.action === "transfer" ? (result.overrides ?? {}) : {};
  }
  const active = currentFilamentDraft({ ...state, filamentDrafts });
  if (active) {
    const [source, edits] = active;
    let destination: string | null = null;
    if (newPrinter !== null) {
      const base = rememberedFilaments && rememberedFilaments.length > 0 ? rememberedFilaments : [""];
      const selected = await catalog.selectCompatibleFilaments(
        newPrinter,
        targetProcess,
        [...base],
        [...state.installedFilaments],
      );
      destination = selected[0] || null;
    }
    const result = await askPresetLeave("filament", source, edits, destination, switchKind, oldPrinter, newPrinter);
    if (result.action === "cancel") return { allowed: false, processDraft, filamentDrafts };
    if (result.action === "transfer") {
      filamentDrafts = {
        ...withoutFilamentDraft(useApp.getState().filamentDrafts, source),
        [destination ?? source]: result.overrides ?? {},
      };
    } else {
      filamentDrafts = withoutFilamentDraft(useApp.getState().filamentDrafts, source);
    }
  }
  return { allowed: true, processDraft, filamentDrafts };
}

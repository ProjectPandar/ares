import type { ConfigOverrides, InstalledPrinters, PresetKind } from "@ares-slicer/wasm";
import { presetNameContext, presetSaveContext } from "../sidebar/presetSaveContext";
import { presetCatalog } from "./presetCatalog";
import { saveFilamentPreset, saveProcessAs } from "./presets";
import { savePrinterAs } from "./printerPresetActions";
import { invalidatedSlices, useApp } from "./store";
import { askUnsavedPresetDialog, buildPresetSection, overridesFromConfig, type UnsavedSection } from "./unsavedChanges";

function clearPresetDrafts() {
  useApp.setState(({ slice }) => ({
    processDraft: {},
    printerDraft: {},
    filamentDrafts: {},
    ...invalidatedSlices(slice),
  }));
}

async function changedSections(): Promise<UnsavedSection[]> {
  const { presetSelection, printerDraft, processDraft, filamentDrafts } = useApp.getState();
  // The question about the project itself covers the edits of an opened project.
  if (!presetSelection) return [];
  const entries: { kind: PresetKind; source: string; edits: ConfigOverrides }[] = [];
  if (Object.keys(printerDraft).length > 0) {
    entries.push({ kind: "machine", source: presetSelection.printer, edits: printerDraft });
  }
  if (presetSelection.process && Object.keys(processDraft).length > 0) {
    entries.push({ kind: "process", source: presetSelection.process, edits: processDraft });
  }
  for (const [source, edits] of Object.entries(filamentDrafts)) {
    if (Object.keys(edits).length > 0) entries.push({ kind: "filament", source, edits });
  }
  const sections = await Promise.all(
    entries.map(({ kind, source, edits }) => buildPresetSection({ kind, source, edits, destination: null })),
  );
  return sections.filter((section): section is UnsavedSection => section !== null);
}

async function keepSections(sections: UnsavedSection[], selected: Record<string, string[]>) {
  const catalog = await presetCatalog();
  let printerDraft: ConfigOverrides = {};
  let processDraft: ConfigOverrides = {};
  const filamentDrafts: Record<string, ConfigOverrides> = {};
  for (const section of sections) {
    const rows = selected[section.id] ?? [];
    const config = await catalog.presetKeepConfig(section.kind, section.source, section.edits, rows);
    const overrides = await overridesFromConfig(section.kind, section.source, config);
    if (section.kind === "machine") printerDraft = overrides;
    else if (section.kind === "process") processDraft = overrides;
    else if (Object.keys(overrides).length > 0) filamentDrafts[section.source] = overrides;
  }
  useApp.setState(({ slice }) => ({
    printerDraft,
    processDraft,
    filamentDrafts,
    ...invalidatedSlices(slice),
  }));
}

async function saveSections(
  sections: UnsavedSection[],
  selected: Record<string, string[]>,
  names: Record<string, string>,
  choices: Record<string, import("../shell/PresetSaveNamesDialog").SaveNameOptions> | undefined,
) {
  const catalog = await presetCatalog();
  const rank: Record<PresetKind, number> = { process: 0, filament: 1, machine: 2 };
  const ordered = [...sections].sort((left, right) => rank[left.kind] - rank[right.kind]);
  for (const section of ordered) {
    const name = names[section.id] ?? section.source;
    const rows = selected[section.id] ?? [];
    const saved = await catalog.presetSavedConfig(section.kind, section.source, section.edits, rows);
    const overrides = await overridesFromConfig(section.kind, section.source, saved);
    const check = await catalog.presetCheckName(section.kind, name, section.source, presetNameContext());
    const choice = choices?.[section.id];
    const context = presetSaveContext();
    const options = {
      overwrite: choice?.overwrite ?? check.overwrite,
      detach: choice?.detach,
      save_to_project: choice?.save_to_project ?? check.project_embedded,
      active_printer: context.printer,
      active_process: context.process,
      installed_filaments: context.installed,
    };
    if (section.kind === "process") {
      await saveProcessAs(section.source, name, options, overrides);
    } else if (section.kind === "filament") {
      const selection = useApp.getState().presetSelection;
      const slot = Math.max(0, selection?.filaments.indexOf(section.source) ?? 0);
      await saveFilamentPreset(section.source, name, slot, options, overrides);
    } else {
      await savePrinterAs(section.source, name, options, overrides);
    }
  }
}

/**
 * The second query of new/open project (`Plater.cpp:16119-16133`, `:16213-16223`): one
 * dialog for every changed preset; Cancel returns false without touching any draft.
 */
export async function confirmPresetChanges(
  leave: "newproject" | "openproject",
  projectSaved: boolean,
): Promise<boolean> {
  const { printerDraft, processDraft, filamentDrafts } = useApp.getState();
  const hasDrafts =
    Object.keys(printerDraft).length > 0 ||
    Object.keys(processDraft).length > 0 ||
    Object.values(filamentDrafts).some((edits) => Object.keys(edits).length > 0);
  const sections = await changedSections();
  if (sections.length === 0) {
    if (hasDrafts) clearPresetDrafts();
    return true;
  }
  const catalog = await presetCatalog();
  const prompt = await catalog.projectPresetPrompt(leave, projectSaved);
  if (!prompt) return true;
  const result = await askUnsavedPresetDialog({
    title: `${prompt.title}: unsaved changes`,
    header: prompt.header,
    sections,
    actions: prompt.actions,
    remember: prompt.remember,
    onSave: async (selected, names, choices) => {
      await saveSections(sections, selected, names, choices);
    },
  });
  if (result.action === "cancel") return false;
  if (result.action === "transfer") {
    await keepSections(sections, result.selected);
    return true;
  }
  clearPresetDrafts();
  return true;
}

export interface WizardKeep {
  machine?: ConfigOverrides;
  process?: ConfigOverrides;
  filaments: Record<string, ConfigOverrides>;
}

/**
 * ConfigWizard / GuideFrame `check_and_keep_current_preset_changes(caption, header, KEEP|SAVE, &apply)`
 * (`GUI_App.cpp:9410-9488`): the constructor-1 dialog with the package caption, generic line,
 * Transfer/Discard/Save and no Remember. Transfer caches selected whole values for after the wizard.
 */
export async function wizardPresetPrompt(next: {
  printers?: InstalledPrinters;
  filaments: readonly string[];
}): Promise<{ proceed: boolean; keep?: WizardKeep }> {
  const state = useApp.getState();
  const printersChanged =
    next.printers !== undefined && JSON.stringify(next.printers) !== JSON.stringify(state.installedPrinters);
  const filamentsChanged = [...next.filaments].sort().join("\0") !== [...state.installedFilaments].sort().join("\0");
  if (!printersChanged && !filamentsChanged) return { proceed: true };
  const sections = await changedSections();
  if (sections.length === 0) return { proceed: true };
  const result = await askUnsavedPresetDialog({
    title: "Configuration package changed: unsaved changes",
    header:
      "You have previously modified your settings.\nYou can discard the preset values you have modified, or choose to transfer the modified values to the new project",
    sections,
    actions: ["transfer", "discard", "save"],
    remember: false,
    onSave: async (selected, names, choices) => {
      await saveSections(sections, selected, names, choices);
    },
  });
  if (result.action === "cancel") return { proceed: false };
  if (result.action !== "transfer") {
    clearPresetDrafts();
    return { proceed: true };
  }
  const catalog = await presetCatalog();
  const keep: WizardKeep = { filaments: {} };
  for (const section of sections) {
    const rows = result.selected[section.id] ?? [];
    const config = await catalog.presetKeepConfig(section.kind, section.source, section.edits, rows);
    const overrides = await overridesFromConfig(section.kind, section.source, config);
    if (section.kind === "machine") keep.machine = overrides;
    else if (section.kind === "process") keep.process = overrides;
    else keep.filaments[section.source] = overrides;
  }
  clearPresetDrafts();
  return { proceed: true, keep };
}

/** `apply_keeped_preset_modifications` (`GUI_App.cpp:9393-9401`): apply the cache to the current tabs. */
export function applyWizardKeep(keep: WizardKeep) {
  const { presetSelection, filamentDrafts } = useApp.getState();
  if (!presetSelection) return;
  const filaments = { ...filamentDrafts };
  for (const [source, overrides] of Object.entries(keep.filaments)) {
    const target = presetSelection.filaments.includes(source) ? source : presetSelection.filaments[0];
    if (target && Object.keys(overrides).length > 0) filaments[target] = overrides;
  }
  useApp.setState(({ slice }) => ({
    ...(keep.machine && Object.keys(keep.machine).length > 0 ? { printerDraft: keep.machine } : {}),
    ...(keep.process && Object.keys(keep.process).length > 0 ? { processDraft: keep.process } : {}),
    ...(Object.keys(filaments).length > 0 ? { filamentDrafts: filaments } : {}),
    ...invalidatedSlices(slice),
  }));
}

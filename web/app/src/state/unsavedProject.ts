import type { ConfigOverrides, PresetKind } from "@ares-slicer/wasm";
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
    if (hasDrafts && leave === "newproject") clearPresetDrafts();
    return true;
  }
  const catalog = await presetCatalog();
  const prompt = await catalog.projectPresetPrompt(leave, projectSaved);
  if (!prompt) return true;
  const result = await askUnsavedPresetDialog({
    title: prompt.title,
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
  // Discard keeps the edits when a project is opened (GUI_App.cpp:9358-9391); New Project resets them (:9410-9453).
  if (result.action === "save" || leave === "newproject") clearPresetDrafts();
  return true;
}

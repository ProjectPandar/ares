import type {
  ConfigOverrides,
  OpenedPreset,
  OpenedPresetValue,
  OpenedPresets,
  OptionValue,
  ParsedPresetBundle,
  PlaterSession,
  ProjectSettings,
} from "@ares-slicer/wasm";
import { projectFilamentState } from "./presetPersistence";
import { addImportFiles, removeImportFiles } from "./presetCatalog";
import { slicer } from "./slicer";
import { type PresetSelection, useApp } from "./store";

function optionValue(value: OpenedPresetValue): OptionValue {
  if (Array.isArray(value)) return value.map(optionValue);
  return value;
}

function draftOf(preset: OpenedPreset): ConfigOverrides {
  return Object.fromEntries(
    Object.entries(preset.values).map(([key, value]) => [key, optionValue(value)]),
  ) as ConfigOverrides;
}

/** Overlay values as the draft edits of the receiver presets. */
export function publishedDrafts(opened: OpenedPresets) {
  const processDraft = opened.process.dirty ? draftOf(opened.process) : {};
  const printerDraft = opened.printer.dirty ? draftOf(opened.printer) : {};
  const filamentDrafts: Record<string, ConfigOverrides> = {};
  for (const filament of opened.filaments) {
    if (!filament.dirty || Object.keys(filament.values).length === 0) continue;
    filamentDrafts[filament.name] = draftOf(filament);
  }
  return { processDraft, printerDraft, filamentDrafts };
}

/** The receiver selection with the overlay's slot names and project arrays. */
export function publishedSelection(
  opened: OpenedPresets,
  previous: PresetSelection | null,
  settings: ProjectSettings | null,
): PresetSelection {
  const base: PresetSelection = previous ?? {
    printer: opened.printer.name,
    process: opened.process.name,
    filaments: opened.filaments.map(({ name }) => name),
  };
  return {
    ...base,
    printer: opened.printer.name,
    process: opened.process.name,
    filaments: opened.filaments.map(({ name }) => name),
    filamentProject: (settings
      ? projectFilamentState(settings)
      : base.filamentProject) as PresetSelection["filamentProject"],
  };
}

const projectImportFiles = new Set<ParsedPresetBundle>();

function addProjectImportFiles(files: readonly { input: Uint8Array; filename: string; parsed: ParsedPresetBundle }[]) {
  if (files.length === 0) return;
  for (const file of files) projectImportFiles.add(file.parsed);
  addImportFiles(files);
  useApp.setState(({ presetImports }) => ({
    presetImports: [...presetImports, ...files.map(({ parsed }) => parsed)],
  }));
}

export function clearProjectImportFiles() {
  if (projectImportFiles.size === 0) return;
  const removed = new Set(projectImportFiles);
  projectImportFiles.clear();
  removeImportFiles(removed);
  useApp.setState(({ presetImports }) => ({
    presetImports: presetImports.filter((parsed) => !removed.has(parsed)),
  }));
}

/** Adds detached published filament copies to the catalog as project presets. */
export async function installPublishedPresets(plater: PlaterSession, opened: OpenedPresets) {
  const embedded = opened.filaments.filter(({ origin }) => origin === "project_embedded");
  if (embedded.length === 0) return;
  const bundle = await plater.currentProfiles();
  const files: { input: Uint8Array; filename: string; parsed: ParsedPresetBundle }[] = [];
  for (const { name } of embedded) {
    const profile = bundle.profiles.find((entry) => entry.type === "filament" && entry.name === name);
    if (!profile) continue;
    const document = JSON.stringify({
      ...profile,
      type: "filament",
      name,
      from: "project",
      version: "02.05.00.00",
      instantiation: "true",
    });
    const input = new TextEncoder().encode(document);
    const parsed = await slicer.parsePresetBundle(input, `published-${name}.json`);
    files.push({ input, filename: `published-${name}.json`, parsed });
  }
  addProjectImportFiles(files);
}

export function clearPublishedSelection() {
  useApp.setState({ publishedOpen: null });
}

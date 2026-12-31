import type {
  ConfigOverrides,
  ImportedPreset,
  OpenedPreset,
  OpenedPresetDocument,
  OpenedPresets,
  ParsedPresetBundle,
  PlaterSession,
  ProjectSettings,
  PublishedOpenReport,
  Scene,
} from "@ares-slicer/wasm";
import { projectFilamentState, saveProjectSelection } from "./presetPersistence";
import { updateCompatible } from "./presets";
import { addImportFiles, removeImportFiles } from "./presetCatalog";
import { slicer } from "./slicer";
import { type PresetSelection, useApp } from "./store";

function draftOf(preset: OpenedPreset): ConfigOverrides {
  return Object.fromEntries(Object.entries(preset.values));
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
    filamentProject: settings ? projectFilamentState(settings) : base.filamentProject,
  };
}

/** The published branch of the import state: receiver selection, overlay drafts and report. */
export async function publishedImport(
  opened: OpenedPresets | null,
  report: PublishedOpenReport | null,
  settings: ProjectSettings | null,
) {
  if (!opened || !report) return null;
  await installPublishedProjectDocuments(opened);
  return {
    presetSelection: publishedSelection(opened, useApp.getState().presetSelection, settings),
    compatible: { status: "filtering" as const },
    ...publishedDrafts(opened),
    publishedOpen: report,
    projectName: "Untitled",
    projectFile: null,
  };
}

export async function readPublishedOpen(plater: PlaterSession | null) {
  if (!plater) return [null, null] as const;
  return Promise.all([plater.publishedOpen(), plater.openedPresets()]);
}

export function publishedNotice(report: PublishedOpenReport | null) {
  return report?.notifications.join("\n\n");
}

/** Installs the published detached presets and filters the receiver selection. */
export async function finishPublishedImport(plater: PlaterSession, scene: Scene) {
  const openedFile = useApp.getState().file;
  const stillPublished = () => useApp.getState().plater === plater && useApp.getState().file === openedFile;
  await updateCompatible(undefined, stillPublished, "never");
  if (stillPublished() && scene.settings) saveProjectSelection(scene.settings);
}

type ProjectImportOrigin = OpenedPresetDocument["origin"];

const projectImportFiles = new Map<ParsedPresetBundle, ProjectImportOrigin>();

function addProjectImportFiles(
  files: readonly { input: Uint8Array; filename: string; parsed: ParsedPresetBundle; origin: ProjectImportOrigin }[],
) {
  if (files.length === 0) return;
  for (const file of files) projectImportFiles.set(file.parsed, file.origin);
  addImportFiles(files);
  useApp.setState(({ presetImports }) => ({
    presetImports: [...presetImports, ...files.map(({ parsed }) => parsed)],
  }));
}

export function installExternalPresetProfiles(profiles: readonly ImportedPreset[], bundle: ParsedPresetBundle) {
  if (profiles.length === 0) return;
  const encoder = new TextEncoder();
  const files = profiles.map((profile) => {
    const input = encoder.encode(JSON.stringify(profile));
    const filename = `${profile.type}-${profile.name}.json`;
    return { input, filename, parsed: { ...bundle, profiles: [profile] }, origin: "external" as const };
  });
  addProjectImportFiles(files);
}

export function clearProjectImportFiles(origin?: ProjectImportOrigin) {
  const removed = new Set(
    [...projectImportFiles]
      .filter(([, fileOrigin]) => origin === undefined || fileOrigin === origin)
      .map(([parsed]) => parsed),
  );
  if (removed.size === 0) return;
  for (const parsed of removed) projectImportFiles.delete(parsed);
  removeImportFiles(removed);
  useApp.setState(({ presetImports }) => ({
    presetImports: presetImports.filter((parsed) => !removed.has(parsed)),
  }));
}

async function installProjectPresetDocuments(documents: readonly OpenedPresetDocument[], origin?: ProjectImportOrigin) {
  const selected = documents.filter((document) => origin === undefined || document.origin === origin);
  if (selected.length === 0) return;
  const files = await Promise.all(
    selected.map(async (document) => {
      const input = new TextEncoder().encode(document.document);
      const filename = `${document.kind}-${document.name}.json`;
      const parsed = await slicer.parsePresetBundle(input, filename);
      return { input, filename, parsed, origin: document.origin };
    }),
  );
  addProjectImportFiles(files);
}

/** Installs the opened project's own and external preset documents as project imports. */
export async function installOpenedProjectDocuments(opened: OpenedPresets | null) {
  clearProjectImportFiles();
  if (opened) await installProjectPresetDocuments(opened.documents);
}

/** Drops the previous project's embedded presets and installs the published detached ones. */
export async function installPublishedProjectDocuments(opened: OpenedPresets) {
  clearProjectImportFiles("project_embedded");
  await installProjectPresetDocuments(opened.documents, "project_embedded");
}

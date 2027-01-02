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
import { updatePrinterPanel } from "./printer";
import { seedNozzleCount } from "./nozzleCount";
import { addImportFiles, removeImportFiles } from "./presetCatalog";
import { slicer } from "./slicer";
import { type PresetSelection, useApp } from "./store";
import { firstString, stringList } from "../sidebar/options";

/** The box's star (`Preset::is_dirty`): an opened overlay sets none by itself, the next edit does (`Preset.cpp:4124-4129`). */
export function showsEdited(
  draft: ConfigOverrides | undefined,
  overlay: ConfigOverrides | undefined,
  editedBefore: boolean,
) {
  return Object.keys(draft ?? {}).length > 0 && (!overlay || editedBefore || draft !== overlay);
}

function draftOf(preset: OpenedPreset, keepVariant: boolean): ConfigOverrides {
  return Object.fromEntries(
    Object.entries(preset.values).filter(([key]) => keepVariant || key !== "filament_extruder_variant"),
  );
}

/** Overlay values as the draft edits of the receiver presets. */
export function publishedDrafts(opened: OpenedPresets, keepVariant = false) {
  const processDraft = opened.process.dirty ? draftOf(opened.process, keepVariant) : {};
  const printerDraft = opened.printer.dirty ? draftOf(opened.printer, keepVariant) : {};
  const filamentDrafts: Record<string, ConfigOverrides> = {};
  for (const filament of opened.filaments) {
    if (!filament.dirty || Object.keys(filament.values).length === 0) continue;
    filamentDrafts[filament.name] = draftOf(filament, keepVariant);
  }
  return { processDraft, printerDraft, filamentDrafts };
}

/** The receiver selection with the overlay's slot names and project arrays. */
export function publishedSelection(
  opened: OpenedPresets,
  previous: PresetSelection | null,
  settings: ProjectSettings | null,
  published: boolean,
): PresetSelection {
  const names = {
    printer: opened.printer.name,
    process: opened.process.name,
    filaments: opened.filaments.map(({ name }) => name),
  };
  if (published) {
    const base: PresetSelection = previous ?? names;
    return {
      ...base,
      ...names,
      filamentProject: settings ? projectFilamentState(settings) : base.filamentProject,
    };
  }
  const project = settings?.project;
  const list = (key: string) => (project && key in project ? stringList(project, key) : undefined);
  const bedType = firstString(project, "curr_bed_type");
  const nozzleVolumeTypes = list("nozzle_volume_type");
  const filamentMapMode = firstString(project, "filament_map_mode");
  const filamentMap = list("filament_map");
  const { filaments: _filaments, ...filamentProject } = opened.slots;
  return {
    ...names,
    filamentProject,
    ...(bedType ? { bedType } : {}),
    ...(nozzleVolumeTypes ? { nozzleVolumeTypes } : {}),
    ...(filamentMapMode ? { filamentMapMode } : {}),
    ...(filamentMap ? { filamentMap } : {}),
  };
}

/** The published branch of the import state: receiver selection, overlay drafts and report. */
export function publishedImport(
  opened: OpenedPresets | null,
  report: PublishedOpenReport | null,
  settings: ProjectSettings | null,
  published: boolean,
) {
  if (!opened) return null;
  const previous = useApp.getState();
  const overlay = publishedDrafts(opened, !published);
  const edit = published
    ? {
        overlay,
        editedBefore: {
          process: Object.keys(previous.processDraft).length > 0,
          printer: Object.keys(previous.printerDraft).length > 0,
          filaments: Object.fromEntries(
            opened.filaments.map((filament) => [
              filament.name,
              Object.keys(previous.filamentDrafts[filament.name] ?? {}).length > 0,
            ]),
          ),
        },
      }
    : null;
  return {
    presetSelection: publishedSelection(opened, previous.presetSelection, settings, published),
    compatible: { status: "filtering" as const },
    ...overlay,
    publishedOpen: report,
    publishedEdit: edit,
    ...(report ? { projectName: "Untitled", projectFile: null } : {}),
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
export async function finishPublishedImport(plater: PlaterSession, scene: Scene, openedProject: boolean) {
  const openedFile = useApp.getState().file;
  const stillPublished = () => useApp.getState().plater === plater && useApp.getState().file === openedFile;
  if (openedProject) {
    await updatePrinterPanel(stillPublished);
    if (stillPublished()) await seedNozzleCount();
  }
  await updateCompatible(undefined, stillPublished, "never");
  if (stillPublished() && scene.settings) saveProjectSelection(scene.settings);
}

type ProjectImportOrigin = OpenedPresetDocument["origin"];
type ProjectImportFile = {
  input: Uint8Array;
  filename: string;
  parsed: ParsedPresetBundle;
  origin: ProjectImportOrigin;
};

const projectImportFiles = new Map<ParsedPresetBundle, ProjectImportOrigin>();

export function clearProjectImportFiles() {
  const removed = new Set(projectImportFiles.keys());
  if (removed.size === 0) return;
  projectImportFiles.clear();
  removeImportFiles(removed);
  useApp.setState(({ presetImports }) => ({
    presetImports: presetImports.filter((parsed) => !removed.has(parsed)),
  }));
}

async function parsePresetFile(
  input: Uint8Array,
  filename: string,
  origin: ProjectImportOrigin,
): Promise<ProjectImportFile> {
  const parsed = await slicer.parsePresetBundle(input, filename);
  return { input, filename, parsed, origin };
}

function parsePublishedDocument(document: OpenedPresetDocument) {
  const input = new TextEncoder().encode(document.document);
  return parsePresetFile(input, `${document.kind}-${document.name}.json`, document.origin);
}

function parseExternalProfile(profile: ImportedPreset) {
  const input = new TextEncoder().encode(JSON.stringify(profile));
  return parsePresetFile(input, `${profile.type}-${String(profile.name)}.json`, "external");
}

export async function preparePublishedImport(
  opened: OpenedPresets,
  externalProfiles: readonly ImportedPreset[],
): Promise<ProjectImportFile[]> {
  const documents = opened.documents.map(parsePublishedDocument);
  return Promise.all([...documents, ...externalProfiles.map(parseExternalProfile)]);
}

export function applyPublishedPresetFiles(files: readonly ProjectImportFile[]) {
  const removed = new Set(
    [...projectImportFiles].filter(([, origin]) => origin === "project_embedded").map(([parsed]) => parsed),
  );
  for (const parsed of removed) projectImportFiles.delete(parsed);
  if (removed.size > 0) removeImportFiles(removed);
  for (const file of files) projectImportFiles.set(file.parsed, file.origin);
  if (files.length > 0) addImportFiles(files);
  const current = useApp.getState().presetImports;
  return [...current.filter((parsed) => !removed.has(parsed)), ...files.map(({ parsed }) => parsed)];
}

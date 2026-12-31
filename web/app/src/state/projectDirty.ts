/**
 * ProjectDirtyStateManager (ProjectDirtyStateManager.cpp:15-128): changed is the undo stack
 * between saved and active, selected presets against the initial ones (only with a project
 * file name), the project config (filament palette/flush, plate type, setting edits) against
 * its initial value, or unsaved preset edits. The close question also treats an empty plate
 * as up to date (`Plater::up_to_date`, Plater.cpp:16676-16690).
 */
import type { AppState } from "./store";
import { useApp } from "./store";
import { markUndoStackSaved } from "./undoRedo";

type DirtyState = Pick<
  AppState,
  "presetSelection" | "overrides" | "processDraft" | "filamentDrafts" | "printerDraft" | "scene" | "projectFile"
>;

let initialPresetSelection: AppState["presetSelection"];
let initialOverrides: AppState["overrides"];
let initialProcessDraft: AppState["processDraft"];
let initialFilamentDrafts: AppState["filamentDrafts"];
let initialPrinterDraft: AppState["printerDraft"];
let initialFilamentSlots: unknown;
let initialFilamentSettings: unknown;
let initialPresets = "null";
let initialProjectConfig = "{}";

const presetNames = (state: DirtyState) => {
  const selection = state.presetSelection;
  if (!selection) return "null";
  return JSON.stringify({
    printer: selection.printer,
    process: selection.process ?? null,
    filaments: selection.filaments,
  });
};

const projectConfig = (state: DirtyState) => {
  const selection = state.presetSelection;
  return JSON.stringify({
    overrides: state.overrides,
    processDraft: state.processDraft,
    filamentDrafts: state.filamentDrafts,
    printerDraft: state.printerDraft,
    filamentProject: selection?.filamentProject ?? null,
    bedType: selection?.bedType ?? null,
    nozzleVolumeTypes: selection?.nozzleVolumeTypes ?? null,
    filamentMapMode: selection?.filamentMapMode ?? null,
    filamentMap: selection?.filamentMap ?? null,
    filamentSlots: state.scene?.filamentSlots ?? null,
    filamentSettings: state.scene?.filamentSettings ?? null,
  });
};

function baseline(state: AppState) {
  const publishedOpen = Boolean(state.publishedOpen) && state.projectFile === null;
  initialPresetSelection = state.presetSelection;
  initialOverrides = state.overrides;
  initialProcessDraft = publishedOpen ? {} : state.processDraft;
  initialFilamentDrafts = publishedOpen ? {} : state.filamentDrafts;
  initialPrinterDraft = publishedOpen ? {} : state.printerDraft;
  initialFilamentSlots = state.scene?.filamentSlots;
  initialFilamentSettings = state.scene?.filamentSettings;
  initialPresets = presetNames(state);
  initialProjectConfig = projectConfig({
    ...state,
    processDraft: initialProcessDraft,
    filamentDrafts: initialFilamentDrafts,
    printerDraft: initialPrinterDraft,
  });
}

function changedFromBaseline(state: AppState) {
  const presetsRefChanged = state.presetSelection !== initialPresetSelection;
  const configRefChanged =
    presetsRefChanged ||
    state.overrides !== initialOverrides ||
    state.processDraft !== initialProcessDraft ||
    state.filamentDrafts !== initialFilamentDrafts ||
    state.printerDraft !== initialPrinterDraft ||
    state.scene?.filamentSlots !== initialFilamentSlots ||
    state.scene?.filamentSettings !== initialFilamentSettings;
  const presetDiff = Boolean(state.projectFile) && presetsRefChanged && presetNames(state) !== initialPresets;
  const configDiff = configRefChanged && projectConfig(state) !== initialProjectConfig;
  return presetDiff || configDiff;
}

/** Title `*` and Save enablement (`is_project_dirty`): an empty plate stays changed. */
export function isProjectDirty(state: AppState = useApp.getState()): boolean {
  return state.undoModified || changedFromBaseline(state);
}

/** The close question and page close (`Plater::up_to_date`): an empty plate is up to date. */
export function isProjectUpToDate(state: AppState = useApp.getState()): boolean {
  return !state.scene || state.scene.objects.length === 0 || !isProjectDirty(state);
}

function refreshDirty() {
  const state = useApp.getState();
  const dirty = isProjectDirty(state);
  if (state.projectDirty !== dirty) useApp.setState({ projectDirty: dirty });
}

/** Save succeeded (download started) or load_project finished: this is the clean state. */
export function markProjectSaved() {
  baseline(useApp.getState());
  markUndoStackSaved();
  refreshDirty();
}

export const markProjectClean = markProjectSaved;

useApp.subscribe((state, previous) => {
  if (state.plater !== previous.plater || state.file !== previous.file) {
    baseline(state);
    const projectName = state.file?.name ?? null;
    if (state.projectName !== projectName || state.projectFile !== null)
      useApp.setState({ projectName, projectFile: null });
  }
  refreshDirty();
});

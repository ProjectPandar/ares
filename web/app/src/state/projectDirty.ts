/**
 * ProjectDirtyStateManager (ProjectDirtyStateManager.cpp:15-128): changed is the undo stack
 * between saved and active, selected presets against the initial ones (only with a project
 * file name), the project config (filament palette/flush, plate type, setting edits) against
 * its initial value, or unsaved preset edits. The close question also treats an empty plate
 * as up to date (`Plater::up_to_date`, Plater.cpp:16676-16690).
 */
import type { AppState } from "./store";
import { useApp } from "./store";
import { isUndoStackModifiedFrom, markUndoStackSaved, undoStackPosition } from "./undoRedo";

type DirtyState = Pick<
  AppState,
  "presetSelection" | "overrides" | "processDraft" | "filamentDrafts" | "printerDraft" | "scene" | "projectFile"
>;

export interface ProjectBaseline {
  presetSelection: AppState["presetSelection"];
  overrides: AppState["overrides"];
  processDraft: AppState["processDraft"];
  filamentDrafts: AppState["filamentDrafts"];
  printerDraft: AppState["printerDraft"];
  filamentSlots: unknown;
  filamentSettings: unknown;
  presets: string;
  projectConfig: string;
  undoPosition: number | null;
}

let savedBaseline: ProjectBaseline = emptyBaseline();
let backupBaseline: ProjectBaseline = emptyBaseline();

function emptyBaseline(): ProjectBaseline {
  return {
    presetSelection: null,
    overrides: {},
    processDraft: {},
    filamentDrafts: {},
    printerDraft: {},
    filamentSlots: undefined,
    filamentSettings: undefined,
    presets: "null",
    projectConfig: "{}",
    undoPosition: null,
  };
}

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

function baseline(state: AppState): ProjectBaseline {
  return {
    presetSelection: state.presetSelection,
    overrides: state.overrides,
    processDraft: state.processDraft,
    filamentDrafts: state.filamentDrafts,
    printerDraft: state.printerDraft,
    filamentSlots: state.scene?.filamentSlots,
    filamentSettings: state.scene?.filamentSettings,
    presets: presetNames(state),
    projectConfig: projectConfig(state),
    undoPosition: undoStackPosition(),
  };
}

function changedFromBaseline(state: AppState, base: ProjectBaseline, undoChanged: boolean): boolean {
  const presetsRefChanged = state.presetSelection !== base.presetSelection;
  const configRefChanged =
    presetsRefChanged ||
    state.overrides !== base.overrides ||
    state.processDraft !== base.processDraft ||
    state.filamentDrafts !== base.filamentDrafts ||
    state.printerDraft !== base.printerDraft ||
    state.scene?.filamentSlots !== base.filamentSlots ||
    state.scene?.filamentSettings !== base.filamentSettings;
  const presetDiff = Boolean(state.projectFile) && presetsRefChanged && presetNames(state) !== base.presets;
  const configDiff = configRefChanged && projectConfig(state) !== base.projectConfig;
  return undoChanged || presetDiff || configDiff;
}

/** Title `*` and Save enablement (`is_project_dirty`): an empty plate stays changed. */
export function isProjectDirty(state: AppState = useApp.getState()): boolean {
  return state.undoModified || changedFromBaseline(state, savedBaseline, false);
}

/** Auto backup's baseline beside the title star: a backup sets only this one. */
export function isProjectChangedForBackup(state: AppState = useApp.getState()): boolean {
  return changedFromBaseline(state, backupBaseline, isUndoStackModifiedFrom(backupBaseline.undoPosition));
}

/** The close question and page close (`Plater::up_to_date`): an empty plate is up to date. */
export function isProjectUpToDate(state: AppState = useApp.getState()): boolean {
  return !state.scene || state.scene.objects.length === 0 || !isProjectDirty(state);
}

/** `Plater::up_to_date(false, true)` for auto backup: an empty plate counts as unchanged. */
export function isProjectUpToDateForBackup(state: AppState = useApp.getState()): boolean {
  return !state.scene || state.scene.objects.length === 0 || !isProjectChangedForBackup(state);
}

function refreshDirty() {
  const state = useApp.getState();
  const dirty = isProjectDirty(state);
  if (state.projectDirty !== dirty) useApp.setState({ projectDirty: dirty });
}

/** Save succeeded (download started) or load_project finished: this is the clean state. */
export function markProjectSaved(point: ProjectBaseline = backupPoint()) {
  savedBaseline = point;
  backupBaseline = point;
  markUndoStackSaved(point.undoPosition);
  refreshDirty();
}

/** The present project state, to be used as the backup baseline once the request succeeds. */
export function backupPoint(): ProjectBaseline {
  return baseline(useApp.getState());
}

/** A successful backup moves only the backup baseline (`m_backup_timestamp`). */
export function markBackupSaved(point: ProjectBaseline) {
  backupBaseline = point;
}

/** A restored backup is shown as changed: both baselines are empty. */
export function markProjectUnsaved() {
  savedBaseline = emptyBaseline();
  backupBaseline = emptyBaseline();
  refreshDirty();
}

export const markProjectClean = markProjectSaved;

useApp.subscribe((state, previous) => {
  if (state.plater !== previous.plater || state.file !== previous.file) {
    const current = baseline(state);
    savedBaseline = current;
    backupBaseline = { ...current, undoPosition: null };
    const projectName = state.file?.name ?? null;
    if (state.projectName !== projectName || state.projectFile !== null)
      useApp.setState({ projectName, projectFile: null, projectHandle: null });
  }
  refreshDirty();
});

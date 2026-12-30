/**
 * ProjectDirtyStateManager (ProjectDirtyStateManager.cpp:15-128): dirty is the undo stack
 * past its saved position, selected presets against the initial ones (only with a project
 * file name), the project config (filament palette/flush, plate type, setting edits)
 * against its initial value, or unsaved preset edits. An empty plate is never changed.
 */
import type { AppState } from "./store";
import { modelFileStem } from "./modelFiles";
import { useApp } from "./store";
import { isUndoStackModified, markUndoStackSaved, onUndoStackChange } from "./undoRedo";

type DirtyState = Pick<AppState, "presetSelection" | "overrides" | "processDraft" | "scene" | "projectName">;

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
  initialPresets = presetNames(state);
  initialProjectConfig = projectConfig(state);
}

export function isProjectDirty(state: AppState = useApp.getState()): boolean {
  if (!state.scene || state.scene.objects.length === 0) return false;
  return (
    isUndoStackModified() ||
    (Boolean(state.projectFile) && presetNames(state) !== initialPresets) ||
    projectConfig(state) !== initialProjectConfig
  );
}

function refreshDirty() {
  const state = useApp.getState();
  const dirty = isProjectDirty(state);
  if (state.projectDirty !== dirty) useApp.setState({ projectDirty: dirty });
}

/** Save succeeded (download started) or a project finished loading; this is the clean state. */
export function markProjectSaved() {
  baseline(useApp.getState());
  markUndoStackSaved();
  refreshDirty();
}

onUndoStackChange(refreshDirty);

useApp.subscribe((state, previous) => {
  if (state.plater !== previous.plater || state.file !== previous.file) {
    baseline(state);
    markUndoStackSaved();
    const projectName = state.file?.name ?? null;
    const projectFile = state.file?.kind === "single" ? modelFileStem(state.file.name) : null;
    if (state.projectName !== projectName || state.projectFile !== projectFile)
      useApp.setState({ projectName, projectFile });
  }
  refreshDirty();
});

// A module imported by the app subscribes before the first state update; sync the initial value.
refreshDirty();

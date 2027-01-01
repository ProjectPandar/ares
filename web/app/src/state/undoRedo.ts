/**
 * Undo and redo of plater edits (Plater::priv::take_snapshot / undo / redo / undo_redo_to,
 * Plater.cpp:15260-15381, 15406, over UndoRedo::Stack, slic3r/Utils/UndoRedo.cpp:937-1145).
 * Before an edit the plater's model and plates are saved with the selection; undo puts back the
 * previous saved state, first saving the shown one so redo can return to it, and a new edit drops
 * the states ahead. A new plater session (a loaded project) starts an empty stack
 * (`SnapshotType::ProjectSeparator`); the worker releases the old session's snapshots with it.
 */
import type { Scene } from "@ares-slicer/wasm";
import type { FilamentSelection } from "./filamentAssignment";
import type { LayerRangeHint, LayerRangeSelection } from "./layerRanges";
import { currentSelectionMode, setSelectionMode, type SelectionMode } from "./selectionMode";
import { applyLayout } from "./plates";
import { useApp } from "./store";

interface Snapshot {
  id: number;
  name?: string;
  currentPlate: number;
  selectedObject: number | null;
  selectedInstance: number | null;
  filamentSelection: FilamentSelection[];
  selectionMode: SelectionMode;
  layerRangeSelection: LayerRangeSelection | null;
  layerRangeHint: LayerRangeHint | null;
  /** The scene geometry and object list at the snapshot, for structural edits. */
  scene: Scene;
  /** `UndoRedo::SnapshotType::GizmoAction`, as opposed to an ordinary `Action`. */
  gizmoAction?: boolean;
  /** The open gizmo (`GLGizmosManager::m_current`) stored with the snapshot. */
  gizmo: string | null;
}

type GizmoId = string | null;
let snapshots: Snapshot[] = [];
/** The index of the shown state; `snapshots.length` while it is not saved (the topmost state). */
let active = 0;
/** The saved stack position (`UndoRedo::Stack::m_saved_snapshot_time`); null = unknown/modified. */
let savedIndex: number | null = 0;
/** Target of the last snapshot load requested, while its reply (or a later one) is on the way. */
let pendingTarget: number | null = null;
/** Increases with every undo/redo load request; only the latest reply is applied. */
let loadToken = 0;
/** Index of the first GizmoAction snapshot since the tool opened, or null. */
let gizmoFloor: number | null = null;
let currentGizmo: GizmoId = null;
let restoreGizmo: ((gizmo: GizmoId) => boolean) | undefined;
/** The tool that was open before the current activation, for the EnteringGizmo snapshot. */
let previousGizmo: GizmoId | undefined;
/** Gizmo a snapshot load is activating: enter/leave effects from that render must not take snapshots. */
let restoredGizmo: GizmoId | undefined;
const modifiesProject = (snapshot: Snapshot) => !snapshot.name?.endsWith("!");
/** `StackImpl::project_modified` (`UndoRedo.cpp:1302-1337`): saved is a state position. */
export const isUndoStackModified = () => {
  if (savedIndex === null) return true;
  if (savedIndex === active) return false;
  const [begin, end] = savedIndex < active ? [savedIndex, active] : [active, savedIndex];
  return snapshots.slice(begin, end).some(modifiesProject);
};
const changed = () => {
  const modified = isUndoStackModified();
  if (useApp.getState().undoModified !== modified) useApp.setState({ undoModified: modified });
};
export function markUndoStackSaved() {
  savedIndex = active;
  changed();
}

useApp.subscribe(({ plater }, previous) => {
  if (plater === previous.plater) return;
  snapshots = [];
  active = 0;
  // A new plater from load_project becomes clean explicitly; imports stay changed.
  savedIndex = plater ? null : 0;
  pendingTarget = null;
  loadToken += 1;
  gizmoFloor = null;
  currentGizmo = null;
  previousGizmo = undefined;
  restoredGizmo = undefined;
  changed();
});

function capture(name?: string, gizmoAction = false, pending?: Snapshot): Snapshot {
  const {
    plater,
    scene,
    currentPlate,
    selectedObject,
    selectedInstance,
    filamentSelection,
    layerRangeSelection,
    layerRangeHint,
  } = useApp.getState();
  const from = pending ?? (pendingTarget !== null ? snapshots[pendingTarget] : undefined);
  return {
    id: plater!.takeSnapshot(),
    name,
    currentPlate: from ? from.currentPlate : currentPlate,
    selectedObject: from ? from.selectedObject : selectedObject,
    selectedInstance: from ? from.selectedInstance : selectedInstance,
    filamentSelection: from ? from.filamentSelection : filamentSelection,
    selectionMode: from ? from.selectionMode : currentSelectionMode(),
    layerRangeSelection: from ? from.layerRangeSelection : layerRangeSelection,
    layerRangeHint: from ? from.layerRangeHint : layerRangeHint,
    scene: from ? from.scene : scene!,
    gizmoAction,
    gizmo: from ? from.gizmo : currentGizmo,
  };
}

function captureEntering(name?: string, pending?: Snapshot): Snapshot {
  const snapshot = capture(name, false, pending);
  snapshot.gizmo = previousGizmo !== undefined ? previousGizmo : snapshot.gizmo;
  previousGizmo = undefined;
  return snapshot;
}

/** The Viewport's open gizmo, stored in snapshots (`GLGizmosManager::save`). */
export function setOpenGizmo(gizmo: GizmoId, previous: GizmoId) {
  if (gizmo !== currentGizmo) previousGizmo = gizmo === null ? undefined : previous;
  currentGizmo = gizmo;
}

/** The Viewport's gizmo setter used to restore `m_current` when loading a snapshot. */
export function registerGizmoRestorer(restore: (gizmo: GizmoId) => boolean) {
  restoreGizmo = restore;
  return () => {
    if (restoreGizmo === restore) restoreGizmo = undefined;
  };
}

/** Saves the plater before an edit (`Plater::TakeSnapshot`). A `gizmoAction` is a painting-tool action. */
export function takeSnapshot(name?: string, gizmoAction = false) {
  previousGizmo = undefined;
  const pending = pendingTarget !== null ? snapshots[pendingTarget] : undefined;
  if (pendingTarget !== null) {
    pendingTarget = null;
    loadToken += 1;
  }
  const dropped = snapshots.splice(active);
  if (dropped.length) void useApp.getState().plater!.dropSnapshots(dropped.map(({ id }) => id));
  if (savedIndex !== null && savedIndex >= active) {
    const at = savedIndex - active;
    if (at < dropped.length)
      // `StackImpl::release_snapshots` (`UndoRedo.cpp:1153-1180`): keep the saved state
      // only when no dropped snapshot before it changes the project.
      savedIndex = dropped.slice(0, at).some(modifiesProject) ? null : active;
  }
  snapshots.push(capture(name, gizmoAction, pending));
  active = snapshots.length;
  changed();
}

/**
 * Opens a gizmo: the EnteringGizmo snapshot cuts the redo branch at the introduction of the open tool
 * (`Plater.cpp:15363-15365`, `GLGizmosManager.cpp:1492-1500`), and records the start of its action row.
 */
export function enterGizmo() {
  if (restoredGizmo !== undefined) {
    const expected = restoredGizmo;
    restoredGizmo = undefined;
    if (expected !== null) return;
  }
  const pending = pendingTarget !== null ? snapshots[pendingTarget] : undefined;
  if (pendingTarget !== null) {
    pendingTarget = null;
    loadToken += 1;
  }
  const dropped = snapshots.splice(active);
  if (dropped.length) void useApp.getState().plater!.dropSnapshots(dropped.map(({ id }) => id));
  snapshots.push(captureEntering(undefined, pending));
  active = snapshots.length;
  gizmoFloor = active;
}

/**
 * Leaves a gizmo (`Plater.cpp:15365-15373`, `UndoRedo.cpp:983-1007`): cuts the redo branch, then from
 * the floor on drops every GizmoAction whose predecessor is a GizmoAction too, keeping the first of
 * each row. Creates no snapshot.
 */
export async function leaveGizmo() {
  if (restoredGizmo !== undefined) {
    if (restoredGizmo === null) restoredGizmo = undefined;
    return;
  }
  previousGizmo = undefined;
  const future = snapshots.splice(active + 1);
  const floor = gizmoFloor;
  gizmoFloor = null;
  const dropped = [...future];
  if (floor !== null) {
    const shown = active < snapshots.length ? snapshots[active] : null;
    const kept: Snapshot[] = [];
    for (const [index, snapshot] of snapshots.entries()) {
      if (index > floor && snapshot.gizmoAction && snapshots[index - 1].gizmoAction) {
        dropped.push(snapshot);
        continue;
      }
      kept.push(snapshot);
    }
    snapshots = kept;
    active = shown !== null && kept.includes(shown) ? kept.indexOf(shown) : kept.length;
  }
  const plater = useApp.getState().plater;
  if (dropped.length && plater) await plater.dropSnapshots(dropped.map(({ id }) => id));
}

/** Undo and redo wait for a running arrange (`undo_redo_blocked_by_job`) and slice. */
function blocked() {
  const { plater, arranging, slice } = useApp.getState();
  return !plater || arranging || slice.status === "slicing";
}

const before = (index: number) => {
  for (let candidate = index - 1; candidate >= 0; candidate--)
    if (modifiesProject(snapshots[candidate])) return candidate;
  return -1;
};
const after = (index: number) => {
  for (let candidate = index + 1; candidate < snapshots.length; candidate++)
    if (modifiesProject(snapshots[candidate])) return candidate;
  return -1;
};

/** `Plater::can_undo` / `can_redo` for the Edit menu. */
export const canUndo = () => !blocked() && before(active) >= 0;
export const canRedo = () => !blocked() && after(active) >= 0;

export async function undo() {
  const { plater } = useApp.getState();
  if (!plater || blocked()) return;
  // Inside a gizmo the stack starts with its non-modifying EnteringGizmo snapshot.
  if (active === snapshots.length && active === gizmoFloor) return;
  const target = before(active);
  if (target < 0) return;
  const previous = active;
  const pushed = active === snapshots.length ? capture() : null;
  if (pushed) snapshots.push(pushed);
  active = target;
  changed();
  try {
    await load(plater, target);
  } catch (error) {
    if (pushed && useApp.getState().plater === plater) {
      const at = snapshots.indexOf(pushed);
      if (at >= 0) snapshots.splice(at, 1);
      void plater.dropSnapshots([pushed.id]);
      if (active === target) active = previous;
      changed();
    } else if (active === target) {
      active = previous;
      changed();
    }
    throw error;
  }
}

export async function redo() {
  const { plater } = useApp.getState();
  if (!plater || blocked()) return;
  const target = after(active);
  if (target < 0) return;
  const previous = active;
  active = target;
  changed();
  try {
    await load(plater, target);
  } catch (error) {
    if (active === target) {
      active = previous;
      changed();
    }
    throw error;
  }
}

/** Drops the snapshot saved for an edit that failed before changing the plater. */
export async function discardSnapshot() {
  const { plater } = useApp.getState();
  if (!plater || active === 0 || active !== snapshots.length) return;
  const snapshot = snapshots.pop()!;
  active = snapshots.length;
  if (savedIndex !== null && savedIndex > active) savedIndex = active;
  changed();
  await plater.dropSnapshots([snapshot.id]);
}

async function load(plater: NonNullable<ReturnType<typeof useApp.getState>["plater"]>, index: number) {
  const snapshot = snapshots[index];
  const token = ++loadToken;
  pendingTarget = index;
  try {
    const layout = await plater.loadSnapshot(snapshot.id);
    if (useApp.getState().plater !== plater || token !== loadToken) return;
    pendingTarget = null;
    setSelectionMode(snapshot.selectionMode);
    useApp.setState({
      selectedObject: snapshot.selectedObject,
      selectedInstance: snapshot.selectedInstance,
      filamentSelection: snapshot.filamentSelection,
      layerRangeSelection: snapshot.layerRangeSelection,
      layerRangeHint: snapshot.layerRangeHint,
      spiralVasePrompt: null,
    });
    applyLayout(layout, snapshot.currentPlate, snapshot.scene.objects, snapshot.scene);
    restoredGizmo = undefined;
    if (restoreGizmo?.(snapshot.gizmo)) restoredGizmo = snapshot.gizmo;
    changed();
  } catch (error) {
    if (token === loadToken) pendingTarget = null;
    throw error;
  }
}

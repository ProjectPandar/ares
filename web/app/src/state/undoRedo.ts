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
import { applyLayout } from "./plates";
import { useApp } from "./store";

interface Snapshot {
  id: number;
  name?: string;
  currentPlate: number;
  selectedObject: number | null;
  selectedInstance: number | null;
  filamentSelection: FilamentSelection[];
  /** The scene geometry and object list at the snapshot, for structural edits. */
  scene: Scene;
  /** `UndoRedo::SnapshotType::GizmoAction`, as opposed to an ordinary `Action`. */
  gizmoAction?: boolean;
}

let snapshots: Snapshot[] = [];
/** The index of the shown state; `snapshots.length` while it is not saved (the topmost state). */
let active = 0;
let restoring = false;
/** Index of the first GizmoAction snapshot since the painting tool opened, or null. */
let gizmoFloor: number | null = null;

useApp.subscribe(({ plater }, previous) => {
  if (plater === previous.plater) return;
  snapshots = [];
  active = 0;
  restoring = false;
  gizmoFloor = null;
});

function capture(name?: string, gizmoAction = false): Snapshot {
  const { plater, scene, currentPlate, selectedObject, selectedInstance, filamentSelection } = useApp.getState();
  return {
    id: plater!.takeSnapshot(),
    name,
    currentPlate,
    selectedObject,
    selectedInstance,
    filamentSelection,
    scene: scene!,
    gizmoAction,
  };
}

/** Saves the plater before an edit (`Plater::TakeSnapshot`). A `gizmoAction` is a painting-tool action. */
export function takeSnapshot(name?: string, gizmoAction = false) {
  const dropped = snapshots.splice(active);
  if (dropped.length) void useApp.getState().plater!.dropSnapshots(dropped.map(({ id }) => id));
  if (gizmoAction && (gizmoFloor === null || gizmoFloor > snapshots.length)) gizmoFloor = snapshots.length;
  snapshots.push(capture(name, gizmoAction));
  active = snapshots.length;
}

/**
 * Leaving a painting tool (`GLGizmosManager.cpp:1479-1499`, `Plater.cpp:15365-15373`,
 * `UndoRedo.cpp:983-1007`): drops the redo branch after the shown state, then keeps only the first
 * GizmoAction of every consecutive row since the tool opened, renaming it `name`. Creates no entry.
 */
export async function leaveGizmo(name: string) {
  const plater = useApp.getState().plater;
  const dropped = active < snapshots.length ? snapshots.splice(active + 1) : [];
  const start = gizmoFloor;
  gizmoFloor = null;
  if (start !== null) {
    const current = active < snapshots.length ? snapshots[active] : null;
    const implicit = active === snapshots.length;
    const kept: Snapshot[] = [];
    const removed = new Set<Snapshot>();
    let index = 0;
    while (index < start && index < snapshots.length) kept.push(snapshots[index++]);
    while (index < snapshots.length) {
      const snapshot = snapshots[index++];
      if (!snapshot.gizmoAction) {
        kept.push(snapshot);
        continue;
      }
      snapshot.name = name;
      kept.push(snapshot);
      while (index < snapshots.length && snapshots[index].gizmoAction) {
        dropped.push(snapshots[index++]);
      }
    }
    for (const snapshot of dropped) if (!kept.includes(snapshot)) removed.add(snapshot);
    const keptCurrent = current !== null && kept.includes(current);
    const removedBefore = snapshots.slice(0, active).filter((snapshot) => removed.has(snapshot)).length;
    snapshots = kept;
    active = implicit || !keptCurrent ? snapshots.length : active - removedBefore;
  } else {
    snapshots.splice(active + 1);
  }
  if (dropped.length && plater) await plater.dropSnapshots(dropped.map(({ id }) => id));
}

/** Undo and redo wait for a running arrange (`undo_redo_blocked_by_job`), restore, and slice. */
function blocked() {
  const { plater, arranging, slice } = useApp.getState();
  return !plater || restoring || arranging || slice.status === "slicing";
}

/** `Plater::can_undo` / `can_redo` for the Edit menu. */
export const canUndo = () => !blocked() && active > 0;
export const canRedo = () => !blocked() && active + 1 < snapshots.length;

export async function undo() {
  const { plater } = useApp.getState();
  if (!plater || blocked() || active === 0) return;
  const target = active - 1;
  const pushed = active === snapshots.length;
  if (pushed) snapshots.push(capture());
  try {
    await load(plater, target);
  } catch (error) {
    if (pushed && useApp.getState().plater === plater) {
      const extra = snapshots.pop();
      if (extra) void plater.dropSnapshots([extra.id]);
    }
    throw error;
  }
}

export async function redo() {
  const { plater } = useApp.getState();
  if (!plater || blocked() || active + 1 >= snapshots.length) return;
  await load(plater, active + 1);
}

/** Drops the snapshot saved for an edit that failed before changing the plater. */
export async function discardSnapshot() {
  const { plater } = useApp.getState();
  if (!plater || active === 0 || active !== snapshots.length) return;
  const snapshot = snapshots.pop()!;
  active = snapshots.length;
  await plater.dropSnapshots([snapshot.id]);
}

async function load(plater: NonNullable<ReturnType<typeof useApp.getState>["plater"]>, index: number) {
  const { id, currentPlate, selectedObject, selectedInstance, filamentSelection, scene } = snapshots[index];
  restoring = true;
  try {
    const layout = await plater.loadSnapshot(id);
    if (useApp.getState().plater !== plater) return;
    active = index;
    useApp.setState({ selectedObject, selectedInstance, filamentSelection, spiralVasePrompt: null });
    applyLayout(layout, currentPlate, scene.objects, scene);
  } finally {
    if (useApp.getState().plater === plater) restoring = false;
  }
}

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
import { applyLayout } from "./plates";
import { useApp } from "./store";

interface Snapshot {
  id: number;
  name?: string;
  currentPlate: number;
  selectedObject: number | null;
  selectedInstance: number | null;
  filamentSelection: FilamentSelection[];
  layerRangeSelection: LayerRangeSelection | null;
  layerRangeHint: LayerRangeHint | null;
  /** The scene geometry and object list at the snapshot, for structural edits. */
  scene: Scene;
}

let snapshots: Snapshot[] = [];
/** The index of the shown state; `snapshots.length` while it is not saved (the topmost state). */
let active = 0;
let restoring = false;

useApp.subscribe(({ plater }, previous) => {
  if (plater === previous.plater) return;
  snapshots = [];
  active = 0;
  restoring = false;
});

function capture(name?: string): Snapshot {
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
  return {
    id: plater!.takeSnapshot(),
    name,
    currentPlate,
    selectedObject,
    selectedInstance,
    filamentSelection,
    layerRangeSelection,
    layerRangeHint,
    scene: scene!,
  };
}

/** Saves the plater before an edit (`Plater::TakeSnapshot`). */
export function takeSnapshot(name?: string) {
  const dropped = snapshots.splice(active);
  if (dropped.length) void useApp.getState().plater!.dropSnapshots(dropped.map(({ id }) => id));
  snapshots.push(capture(name));
  active = snapshots.length;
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
  const {
    id,
    currentPlate,
    selectedObject,
    selectedInstance,
    filamentSelection,
    layerRangeSelection,
    layerRangeHint,
    scene,
  } = snapshots[index];
  restoring = true;
  try {
    const layout = await plater.loadSnapshot(id);
    if (useApp.getState().plater !== plater) return;
    active = index;
    useApp.setState({
      selectedObject,
      selectedInstance,
      filamentSelection,
      layerRangeSelection,
      layerRangeHint,
      spiralVasePrompt: null,
    });
    applyLayout(layout, currentPlate, scene.objects, scene);
  } finally {
    if (useApp.getState().plater === plater) restoring = false;
  }
}

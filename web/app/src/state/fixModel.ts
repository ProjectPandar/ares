import type { PlaterLayout } from "@ares-slicer/wasm";
import { applyRefreshed } from "./platerOps";
import { keepPaintingAfterMeshChange } from "./persistence";
import { takeSnapshot, discardSnapshot } from "./undoRedo";
import { useApp } from "./store";
import { refuseWhenGizmoOpen } from "./toolbarConflict";

export type FixModelTarget =
  | { kind: "objects"; objects: readonly number[] }
  | { kind: "volumes"; object: number; volumes: readonly number[] }
  | { kind: "all"; allPlates: boolean };

function busy(): boolean {
  const { plater, arranging, orienting, loadingFile, slice } = useApp.getState();
  return !plater || arranging || orienting || loadingFile || slice.status === "slicing";
}

/**
 * `ObjectList::fix_through_cgal` / `fix_all_through_cgal` (`GUI_ObjectList.cpp:6439-6589`):
 * one snapshot `Repairing model object`, repair in the worker, refresh the scene, show the
 * message blocks and the painting-removed notice. `keepPainting` is the app-config preference
 * (`keep_painting`, default false).
 */
export async function fixModel(target: FixModelTarget) {
  if (busy()) return;
  if (refuseWhenGizmoOpen()) return;
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  const keepPainting = keepPaintingAfterMeshChange();
  takeSnapshot("Repairing model object");
  try {
    let result;
    if (target.kind === "objects") result = await plater.fixModel(target.objects, keepPainting);
    else if (target.kind === "volumes")
      result = await plater.fixModelVolumes(target.object, target.volumes, keepPainting);
    else result = await plater.fixAllModels(target.allPlates, keepPainting);
    if (useApp.getState().plater !== plater) return;
    if (result.outcome.modifiedObjects.length > 0) {
      const refreshed = await applyRefreshed(plater, result.layout as PlaterLayout, currentPlate);
      if (!refreshed) return;
    }
    useApp.setState({
      cgalFinishedNotice: result.outcome.message,
      paintingRemovedNotice: result.outcome.paintingNotice,
      toolbarConflictNotice: null,
    });
  } catch (error) {
    await discardSnapshot();
    if (useApp.getState().plater === plater)
      useApp.setState({
        cgalFinishedNotice: error instanceof Error ? error.message : String(error),
        paintingRemovedNotice: null,
        toolbarConflictNotice: null,
      });
  }
}

/** Native `(Repair)` queues `EVT_REPAIR_MODEL`; run after the click event on the same target. */
export function queueObjectInfoRepair(target: FixModelTarget) {
  queueMicrotask(() => {
    void fixModel(target);
  });
}

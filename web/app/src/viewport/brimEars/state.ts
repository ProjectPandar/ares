import type { BrimEarsOperation, BrimEarsResponse, BrimEarsView, PlaterSession } from "@ares-slicer/wasm";
import { create } from "zustand";
import { applyLayout } from "../../state/plates";
import { invalidatedSlices, useApp } from "../../state/store";
import { discardSnapshot, takeSnapshot } from "../../state/undoRedo";

/**
 * `GLGizmoBrimEars`'s editing cache (`GLGizmoBrimEars.cpp:46-90`) and the web-side
 * snapshot ranges. The session owns the core cache; this store mirrors the active
 * view and groups radius changes into the single upstream `"Change brim ear radius"`
 * step.
 */
export const useBrimEars = create<{ view: BrimEarsView | null; pendingRadius: boolean }>(() => ({
  view: null,
  pendingRadius: false,
}));

useApp.subscribe(({ plater }, previous) => {
  if (plater === previous.plater) return;
  useBrimEars.setState({ view: null, pendingRadius: false });
});

function invalidate(plater: PlaterSession) {
  useApp.setState((state) => (state.plater === plater ? invalidatedSlices(state.slice) : {}));
}

async function request(
  operation: BrimEarsOperation,
): Promise<{ plater: PlaterSession; response: BrimEarsResponse } | null> {
  const plater = useApp.getState().plater;
  if (!plater) return null;
  const response = await plater.brimEars(operation);
  if (useApp.getState().plater === plater && operation.op !== "dragMoved") {
    useBrimEars.setState({ view: response.view });
  }
  return { plater, response };
}

/** Ends a wheel/slider radius sequence at the next non-wheel event (`apply_radius_change`). */
export function finishBrimEarRadiusStep() {
  if (useBrimEars.getState().pendingRadius) useBrimEars.setState({ pendingRadius: false });
}

function beginRadiusStep() {
  if (useBrimEars.getState().pendingRadius) return;
  takeSnapshot("Change brim ear radius");
  useBrimEars.setState({ pendingRadius: true });
}

/** Opens the gizmo's cache for one selected full instance (`on_set_state` On + `first_layer_slicer`). */
export async function openBrimEars(object: number, instance: number): Promise<BrimEarsView | null> {
  const result = await request({ op: "open", object, instance });
  if (result) useBrimEars.setState({ pendingRadius: false });
  return result?.response.view ?? null;
}

/** Re-reads the core view after an undo/redo snapshot restored a session cache. */
export async function refreshBrimEars() {
  await request({ op: "view" });
}

/** Leaving the gizmo: always one `"Brim ears edit"` step, even unchanged (`on_set_state` Off). */
export async function closeBrimEars() {
  const { view } = useBrimEars.getState();
  if (!view) return;
  finishBrimEarRadiusStep();
  takeSnapshot("Brim ears edit");
  try {
    const result = await request({ op: "close" });
    if (result) {
      useBrimEars.setState({ view: null, pendingRadius: false });
      invalidate(result.plater);
    }
  } catch (error) {
    if (useApp.getState().plater) await discardSnapshot();
    throw error;
  }
}

/**
 * Left click on the model: one `"Add brim ear"` snapshot before the add, including a
 * rejected duplicate (`GLGizmoBrimEars.cpp:425-454,1091-1100`).
 */
export async function addBrimEar(position: [number, number, number]) {
  finishBrimEarRadiusStep();
  if (!useApp.getState().plater) return;
  takeSnapshot("Add brim ear");
  try {
    const before = useBrimEars.getState().view?.entries.length ?? 0;
    const result = await request({ op: "add", position });
    if (result) {
      if ((result.response.view?.entries.length ?? before) !== before) invalidate(result.plater);
    }
  } catch (error) {
    if (useApp.getState().plater) await discardSnapshot();
    throw error;
  }
}

/** Shift/Alt/plain point selection; selection itself takes no snapshot. */
export async function selectBrimEar(index: number, modifier: "shift" | "alt" | "none" = "none") {
  finishBrimEarRadiusStep();
  const view = useBrimEars.getState().view;
  if (!view) return;
  const selected = view.entries[index]?.selected ?? false;
  if (modifier === "alt") {
    if (selected) await request({ op: "unselect", index });
  } else if (modifier === "shift") {
    await request(selected ? { op: "unselect", index } : { op: "select", index });
  } else {
    await request({ op: "clearSelection" });
    await request({ op: "select", index });
  }
}

/** Add one ear to the selection without toggling, as the selection rectangle's Select state does. */
export async function selectBrimEarForce(index: number) {
  finishBrimEarRadiusStep();
  await request({ op: "select", index });
}

export async function unselectBrimEar(index: number) {
  finishBrimEarRadiusStep();
  await request({ op: "unselect", index });
}

/** Selection rectangle: select or deselect every ear inside it, one request at a time. */
export async function selectBrimEarRange(indices: readonly number[], deselect: boolean) {
  finishBrimEarRadiusStep();
  for (const index of indices) {
    await request({ op: deselect ? "unselect" : "select", index });
  }
}

export async function clearBrimEarSelection() {
  finishBrimEarRadiusStep();
  await request({ op: "clearSelection" });
}

export async function selectAllBrimEars() {
  finishBrimEarRadiusStep();
  await request({ op: "selectAll" });
}

/** Left press on an ear or empty canvas: selects only that ear (`on_start_dragging`). */
export async function beginBrimEarDrag(index: number | null) {
  await request({ op: "dragStart", index });
}

/** Dragging updates the x/y of the object-space hit and revalidates; no model write yet. */
export async function dragBrimEarTo(position: [number, number, number]) {
  await request({ op: "dragTo", position });
}

/** Left release: `"Move support point"` only when the position changed (`on_stop_dragging`). */
export async function endBrimEarDrag() {
  finishBrimEarRadiusStep();
  const moved = await request({ op: "dragMoved" });
  if (!moved) return;
  if (moved.response.dragMoved !== true) {
    await request({ op: "dragEnd" });
    return;
  }
  // on_stop_dragging: put the pre-drag cache back in the snapshot state, then restore
  // the dragged cache; the model stays stale until the next update_model_object.
  await request({ op: "dragPrepareSnapshot" });
  takeSnapshot("Move support point");
  await request({ op: "dragEnd" });
}

/** Right-click on one ear: select only it, then remove under one snapshot (`RightDown`). */
export async function deleteBrimEarAt(index: number) {
  finishBrimEarRadiusStep();
  if (!useApp.getState().plater) return;
  takeSnapshot("Delete brim ear");
  try {
    await request({ op: "clearSelection" });
    await request({ op: "select", index });
    const result = await request({ op: "deleteSelected" });
    if (result) invalidate(result.plater);
  } catch (error) {
    if (useApp.getState().plater) await discardSnapshot();
    throw error;
  }
}

/** Remove → Selected and right-click: `"Delete brim ear"` once per call. */
export async function deleteSelectedBrimEars() {
  finishBrimEarRadiusStep();
  if (!useApp.getState().plater) return;
  takeSnapshot("Delete brim ear");
  try {
    const result = await request({ op: "deleteSelected" });
    if (result) invalidate(result.plater);
  } catch (error) {
    if (useApp.getState().plater) await discardSnapshot();
    throw error;
  }
}

/** Remove → All: disabled for an empty cache; one `"Delete brim ear"` snapshot. */
export async function deleteAllBrimEars() {
  finishBrimEarRadiusStep();
  const view = useBrimEars.getState().view;
  if (!view || view.entries.length === 0) return;
  takeSnapshot("Delete brim ear");
  try {
    const result = await request({ op: "deleteAll" });
    if (result) invalidate(result.plater);
  } catch (error) {
    if (useApp.getState().plater) await discardSnapshot();
    throw error;
  }
}

/** The numeric Brim ear radius drag changes only the new-point radius; no snapshot/update. */
export async function setBrimEarNewRadius(value: number) {
  await request({ op: "setNewRadius", value });
}

/** The slider edits selected ears continuously under one `"Change brim ear radius"` step. */
export async function editBrimEarSelectedRadius(value: number) {
  beginRadiusStep();
  try {
    const result = await request({ op: "setSelectedRadius", value });
    if (result) invalidate(result.plater);
  } catch (error) {
    if (useApp.getState().plater) await discardSnapshot();
    throw error;
  }
}

/** Ctrl + wheel changes the radius by 0.1 in [0.1, 100]; one step for the wheel sequence. */
export async function wheelBrimEarRadius(up: boolean) {
  beginRadiusStep();
  try {
    const result = await request({ op: "wheelRadius", up });
    if (result) invalidate(result.plater);
  } catch (error) {
    if (useApp.getState().plater) await discardSnapshot();
    throw error;
  }
}

/**
 * Auto-generate: one `"Auto generate brim ear"` snapshot per first-layer `ExPolygon`, even when no
 * point is added, then one `find_single` after all areas (`GLGizmoBrimEars.cpp:1015-1039`).
 */
export async function autoGenerateBrimEars() {
  finishBrimEarRadiusStep();
  const view = useBrimEars.getState().view;
  if (!view || !useApp.getState().plater) return;
  const before = view.entries.length;
  const areas = view.firstLayer.length;
  for (let area = 0; area < areas; area++) {
    takeSnapshot("Auto generate brim ear");
    try {
      await request({ op: "autoGenerateArea", area });
    } catch (error) {
      if (useApp.getState().plater) await discardSnapshot();
      throw error;
    }
  }
  const result = await request({ op: "autoGenerateFinish" });
  if (result && (result.response.view?.entries.length ?? before) !== before) invalidate(result.plater);
}

export async function setBrimEarMaxAngle(value: number) {
  finishBrimEarRadiusStep();
  await request({ op: "setMaxAngle", value });
}

export async function setBrimEarDetectionRadius(value: number) {
  finishBrimEarRadiusStep();
  await request({ op: "setDetectionRadius", value });
}

/** The warning link sets `brim_type = painted` with no undo snapshot (`GLGizmoBrimEars.cpp:783-813`). */
export async function setBrimEarsBrimTypePainted() {
  finishBrimEarRadiusStep();
  const result = await request({ op: "setBrimTypePainted" });
  const layout = result?.response.layout;
  if (layout) {
    const { currentPlate } = useApp.getState();
    applyLayout(layout, currentPlate);
  }
}

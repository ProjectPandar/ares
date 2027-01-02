import { create } from "zustand";
import { notifications } from "../../notifications/center";
import { applyRefreshed } from "../../state/platerOps";
import { keepPaintingAfterMeshChange } from "../../state/persistence";
import { selectTargets } from "../../state/selection";
import { useApp } from "../../state/store";
import { showToolError } from "../../state/toolError";
import { discardSnapshot, takeSnapshot } from "../../state/undoRedo";
import type { MeshBooleanToolDeletion } from "@ares-slicer/wasm";

export type MeshBooleanOperation = "union" | "difference" | "intersection";

interface MeshBooleanState {
  objectId: number | null;
  source: number | null;
  tool: number | null;
  operation: MeshBooleanOperation;
  deleteDifference: boolean;
  deleteIntersection: boolean;
  selecting: "source" | "tool";
  running: boolean;
}

// `on_set_state` (`GLGizmoMeshBoolean.cpp:195-196,204-205`) resets local bools, so the two member
// flags keep their value for the whole program run, across closing, reopening and another object.
let deleteDifference = false;
let deleteIntersection = false;

function initialState(): MeshBooleanState {
  return {
    objectId: null,
    source: null,
    tool: null,
    operation: "union",
    deleteDifference,
    deleteIntersection,
    selecting: "source",
    running: false,
  };
}

export const useMeshBoolean = create<MeshBooleanState>(() => initialState());

useApp.subscribe(({ plater }, previous) => {
  if (plater !== previous.plater) useMeshBoolean.setState(initialState());
});

export function openMeshBoolean(objectId: number) {
  useMeshBoolean.setState({ ...initialState(), objectId });
}

export function resetMeshBoolean() {
  useMeshBoolean.setState(initialState());
}

export function closeMeshBoolean() {
  useMeshBoolean.setState(initialState());
  notifications.closeType("mesh-boolean");
}

export function setMeshBooleanOperation(operation: MeshBooleanOperation) {
  useMeshBoolean.setState({ operation });
}

export function setMeshBooleanDeleteInput(operation: "difference" | "intersection", checked: boolean) {
  if (operation === "difference") deleteDifference = checked;
  else deleteIntersection = checked;
  useMeshBoolean.setState(operation === "difference" ? { deleteDifference: checked } : { deleteIntersection: checked });
}

export function selectMeshBooleanSource() {
  useMeshBoolean.setState({ selecting: "source" });
}

export function selectMeshBooleanTool() {
  useMeshBoolean.setState({ selecting: "tool" });
}

export function clearMeshBooleanSource() {
  useMeshBoolean.setState({ source: null });
}

export function clearMeshBooleanTool() {
  useMeshBoolean.setState({ tool: null });
}

/** A click on a part picks source then tool, like `GLGizmoMeshBoolean::gizmo_event`. */
export function pickMeshBooleanVolume(objectId: number, volume: number) {
  const { objectId: open, running, selecting, source, tool } = useMeshBoolean.getState();
  if (open !== objectId || running) return;
  if (selecting === "source")
    useMeshBoolean.setState({ source: volume, tool: tool === volume ? null : tool, selecting: "tool" });
  else useMeshBoolean.setState({ tool: volume, source: source === volume ? null : source });
}

function toolDeletionMessage(outcome: MeshBooleanToolDeletion | null): string | null {
  if (outcome === null || outcome === "deleted") return null;
  if (outcome === "lastSolidPart") return "Deleting the last solid part is not allowed.";
  const { connector, solid, negative } = outcome.partOfCut;
  if (connector) return "Delete connector from object which is a part of cut";
  if (solid) return "Delete solid part from object which is a part of cut";
  if (negative) return "Delete negative volume from object which is a part of cut";
  return null;
}

export async function applyMeshBoolean() {
  const state = useMeshBoolean.getState();
  const app = useApp.getState();
  if (state.running || !app.plater || !app.scene || state.objectId === null) return;
  const objectIndex = app.scene.objects.findIndex(({ id }) => id === state.objectId);
  const object = app.scene.objects[objectIndex];
  if (!object) return;
  const source = object.volumes.findIndex(({ id }) => id === state.source);
  const tool = object.volumes.findIndex(({ id }) => id === state.tool);
  if (source < 0 || tool < 0) return;
  if (app.arranging || app.orienting || app.loadingFile || app.slice.status === "slicing") return;
  const plater = app.plater;
  const currentPlate = app.currentPlate;
  const objectId = state.objectId;
  const deleteInput =
    state.operation === "union"
      ? true
      : state.operation === "difference"
        ? state.deleteDifference
        : state.deleteIntersection;
  useMeshBoolean.setState({ running: true });
  takeSnapshot("Mesh Boolean");
  try {
    const result = await plater.meshBoolean({
      object: objectIndex,
      source,
      tool,
      operation: state.operation,
      deleteInput,
      keepPainting: keepPaintingAfterMeshChange(),
    });
    if (useApp.getState().plater !== plater) return;
    if (result.outcome.status === "failed") {
      await discardSnapshot();
      notifications.publish({
        type: "mesh-boolean",
        level: "warning",
        text: result.outcome.warning,
        testId: "mesh-boolean-warning",
      });
      useMeshBoolean.setState({ running: false });
      return;
    }
    notifications.closeType("mesh-boolean");
    const refusal = toolDeletionMessage(result.outcome.toolDeletion);
    if (refusal) {
      notifications.publish({
        type: "mesh-boolean",
        level: "warning",
        text: refusal,
        testId: "mesh-boolean-warning",
      });
    }
    const refreshed = await applyRefreshed(plater, result.layout, currentPlate);
    if (!refreshed) return;
    if (refreshed.objects.some(({ id }) => id === objectId)) {
      useMeshBoolean.setState({
        objectId,
        source: null,
        tool: null,
        selecting: "source",
        running: false,
      });
      selectTargets([{ object: objectId, volume: result.outcome.newVolumeId }]);
    } else {
      useMeshBoolean.setState({ running: false });
    }
  } catch (error) {
    if (useApp.getState().plater === plater) {
      await discardSnapshot();
      useMeshBoolean.setState({ running: false });
      showToolError(error);
    }
  }
}

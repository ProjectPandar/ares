import type {
  CutConnector,
  CutFrame,
  CutPlaneCutLine,
  CutPlaneDragMove,
  CutPlaneDragRotate,
  CutPlaneResponse,
  CutPlaneState,
} from "@ares-slicer/wasm";
import { create } from "zustand";
import { useApp } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

export function cutFrame(state: CutPlaneState): CutFrame {
  return { center: state.center, rotation: state.rotation };
}

const same = (a: readonly number[], b: readonly number[]) =>
  a.length === b.length && a.every((value, index) => value === b[index]);

interface CutPlaneStore {
  state: CutPlaneState | null;
  connectors: CutConnector[];
  open(object: number, instance: number): Promise<void>;
  close(): Promise<void>;
  setCenter(center: [number, number, number]): Promise<void>;
  setRotation(degrees: [number, number, number]): Promise<void>;
  reset(): Promise<void>;
  flip(): Promise<void>;
  shift(delta: number): Promise<void>;
  dragMove(request: CutPlaneDragMove): Promise<void>;
  dragRotate(request: CutPlaneDragRotate): Promise<void>;
  cutLine(request: CutPlaneCutLine): Promise<void>;
  startGesture(name: string): void;
  complete(): void;
  connectorAdd(position: [number, number, number]): Promise<void>;
  connectorMove(index: number, position: [number, number, number]): Promise<void>;
  connectorRemove(index: number): Promise<void>;
  connectorClear(): Promise<void>;
}

const apply = (response: CutPlaneResponse) => ({
  state: response.state,
  connectors: response.connectors,
});

/** The open cut-plane frame (`GLGizmoCut3D::m_plane_center`, `m_rotation_m`) and connectors. */
export const useCutPlane = create<CutPlaneStore>((set, get) => {
  let gesture = false;
  const run = async (name: string, call: () => Promise<CutPlaneResponse>) => {
    if (!useApp.getState().plater) return;
    takeSnapshot(name, true);
    try {
      set(apply(await call()));
    } catch (error) {
      await discardSnapshot();
      throw error;
    }
  };
  const preview = async (call: () => Promise<CutPlaneResponse>) => {
    const plater = useApp.getState().plater;
    if (!plater) return;
    set(apply(await call()));
  };
  return {
    state: null,
    connectors: [],
    open: async (object, instance) => {
      const plater = useApp.getState().plater;
      if (!plater) return;
      const existing = await plater.cutPlane();
      if (existing.state && existing.state.object === object && existing.state.instance === instance) {
        set(apply(existing));
        return;
      }
      set(apply(await plater.cutPlaneOpen(object, instance)));
    },
    close: async () => {
      await useApp.getState().plater?.cutPlaneClose();
      set({ state: null, connectors: [] });
    },
    setCenter: async (center) => {
      const current = get().state;
      if (!current || same(current.center, center)) return;
      await run("Move cut plane", () => useApp.getState().plater!.cutPlaneSetCenter(center));
    },
    setRotation: async (degrees) => {
      const current = get().state;
      if (!current || same(current.rotationDegrees, degrees)) return;
      await run("Rotate cut plane", () => useApp.getState().plater!.cutPlaneSetRotation(degrees));
    },
    reset: async () => {
      if (!get().state) return;
      await run("Reset cutting plane", () => useApp.getState().plater!.cutPlaneReset());
    },
    flip: async () => {
      if (!get().state) return;
      takeSnapshot("Flip cut plane", true);
      try {
        set(apply(await useApp.getState().plater!.cutPlaneFlip()));
      } catch (error) {
        await discardSnapshot();
        throw error;
      }
    },
    shift: async (delta) => {
      if (!get().state) return;
      await run("Move cut plane", () => useApp.getState().plater!.cutPlaneShift(delta));
    },
    dragMove: (request) => preview(() => useApp.getState().plater!.cutPlaneDragMove(request)),
    dragRotate: (request) => preview(() => useApp.getState().plater!.cutPlaneDragRotate(request)),
    cutLine: async (request) => {
      const plater = useApp.getState().plater;
      if (!plater || !get().state) return;
      takeSnapshot("Cut by line", true);
      try {
        const response = await plater.cutPlaneCutLine(request);
        if (!response.accepted) await discardSnapshot();
        set(apply(response));
      } catch (error) {
        await discardSnapshot();
        throw error;
      }
    },
    startGesture: (name) => {
      if (gesture) return;
      gesture = true;
      takeSnapshot(name, true);
    },
    complete: () => {
      gesture = false;
    },
    connectorAdd: async (position) => {
      await run("Add connector", () => useApp.getState().plater!.cutConnectorAdd(position));
    },
    connectorMove: (index, position) => preview(() => useApp.getState().plater!.cutConnectorMove(index, position)),
    connectorRemove: async (index) => {
      await run("Delete connector", () => useApp.getState().plater!.cutConnectorRemove(index));
    },
    connectorClear: async () => {
      await run("Delete connector", () => useApp.getState().plater!.cutConnectorClear());
    },
  };
});

/** Reloads the frame after undo/redo restored the session snapshot. */
export async function refreshCutPlane() {
  const plater = useApp.getState().plater;
  if (!plater) return;
  try {
    const response = await plater.cutPlane();
    if (useApp.getState().plater === plater) useCutPlane.setState(apply(response));
  } catch {
    // Undo/redo of a closed cut plane has no frame to show.
  }
}

import type { CutFrame, CutPlaneState } from "@ares-slicer/wasm";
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
  open(object: number, instance: number): Promise<void>;
  close(): Promise<void>;
  setCenter(center: [number, number, number]): Promise<void>;
  setRotation(degrees: [number, number, number]): Promise<void>;
  reset(): Promise<void>;
}

/** Reloads the frame after undo/redo restored the session snapshot. */
export async function refreshCutPlane() {
  const plater = useApp.getState().plater;
  if (!plater) return;
  try {
    const state = await plater.cutPlane();
    if (useApp.getState().plater === plater) useCutPlane.setState({ state });
  } catch {
    // Undo/redo of a closed cut plane has no frame to show.
  }
}

/** The open cut-plane frame (`GLGizmoCut3D::m_plane_center`, `m_rotation_m`). */
export const useCutPlane = create<CutPlaneStore>((set, get) => {
  const run = async (name: string, call: () => Promise<CutPlaneState | null>) => {
    const plater = useApp.getState().plater;
    if (!plater) return;
    takeSnapshot(name);
    try {
      const state = await call();
      set({ state });
    } catch (error) {
      await discardSnapshot();
      throw error;
    }
  };
  return {
    state: null,
    open: async (object, instance) => {
      const plater = useApp.getState().plater;
      if (!plater) return;
      set({ state: await plater.cutPlaneOpen(object, instance) });
    },
    close: async () => {
      await useApp.getState().plater?.cutPlaneClose();
      set({ state: null });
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
  };
});

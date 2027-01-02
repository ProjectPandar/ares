import type {
  CutConnector,
  CutConnectorShape,
  CutConnectorStyle,
  CutConnectorType,
  CutConnectorValidation,
  CutFrame,
  CutGroove,
  CutGrooveMetrics,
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

export interface ConnectorSettings {
  type?: CutConnectorType;
  style?: CutConnectorStyle;
  shape?: CutConnectorShape;
  size?: number;
  depth?: number;
  depthTolerance?: number;
  sizeTolerance?: number;
  angle?: number;
  space?: number;
  bulge?: number;
}

export const DEFAULT_CONNECTOR_SETTINGS: ConnectorSettings = {
  type: "plug",
  style: "prism",
  shape: "circle",
  size: 2.5,
  depth: 3,
  depthTolerance: 0.1,
  sizeTolerance: 0,
  angle: 0,
  space: 0.3,
  bulge: 0.15,
};

export function connectorTemplate(settings: ConnectorSettings): CutConnector {
  const value = <K extends keyof ConnectorSettings>(key: K) => settings[key] ?? DEFAULT_CONNECTOR_SETTINGS[key]!;
  return {
    position: [0, 0, 0],
    rotation: [1, 0, 0, 0, 1, 0, 0, 0, 1],
    radius: value("size") / 2,
    height: value("depth"),
    radiusTolerance: value("sizeTolerance") / 2,
    heightTolerance: value("depthTolerance"),
    zAngle: (value("angle") * Math.PI) / 180,
    attributes: { type: value("type"), style: value("style"), shape: value("shape") },
    spaceProportion: value("space"),
    bulgeProportion: value("bulge"),
  };
}

interface CutPlaneStore {
  state: CutPlaneState | null;
  connectors: CutConnector[];
  validation: CutConnectorValidation | null;
  editing: boolean;
  dragging: boolean;
  selected: boolean[];
  settings: ConnectorSettings;
  error: string | null;
  setError(error: string | null): void;
  open(object: number, instance: number): Promise<void>;
  close(): Promise<void>;
  setCenter(center: [number, number, number]): Promise<void>;
  setRotation(degrees: [number, number, number]): Promise<void>;
  reset(): Promise<void>;
  resetCut(): Promise<void>;
  grooveMetrics(frame: CutFrame, groove: CutGroove): Promise<CutGrooveMetrics | null>;
  flip(): Promise<void>;
  togglePart(origin: [number, number, number], direction: [number, number, number]): Promise<void>;
  shift(delta: number): Promise<void>;
  dragMove(request: CutPlaneDragMove): Promise<void>;
  dragRotate(request: CutPlaneDragRotate): Promise<void>;
  cutLine(request: CutPlaneCutLine): Promise<void>;
  startGesture(name: string): void;
  complete(): void;
  setEditing(editing: boolean): Promise<void>;
  setSettings(settings: ConnectorSettings): void;
  selectConnector(index: number, mode: "replace" | "add" | "remove"): void;
  selectAll(): void;
  clearSelection(): void;
  setSelection(selected: boolean[]): void;
  connectorAdd(position: [number, number, number], template: CutConnector): Promise<void>;
  connectorMove(index: number, position: [number, number, number]): Promise<void>;
  connectorRemove(index: number): Promise<void>;
  removeSelectedConnectors(): Promise<void>;
  connectorClear(): Promise<void>;
  cancelConnectors(): Promise<void>;
  replaceConnectors(connectors: CutConnector[], snapshotName?: string): Promise<void>;
  updateSelected(edit: (connector: CutConnector) => CutConnector, snapshotName?: string): Promise<void>;
}

const reconcile = (selected: boolean[], count: number) =>
  selected.length === count ? selected : Array.from({ length: count }, () => false);

/** The open cut-plane frame (`GLGizmoCut3D::m_plane_center`, `m_rotation_m`) and connectors. */
export const useCutPlane = create<CutPlaneStore>((set, get) => {
  const apply = (response: CutPlaneResponse) => {
    set({
      state: response.state,
      connectors: response.connectors,
      validation: response.validation,
      selected: reconcile(get().selected, response.connectors.length),
    });
  };
  const run = async (name: string, call: () => Promise<CutPlaneResponse>) => {
    if (!useApp.getState().plater) return;
    takeSnapshot(name, true);
    try {
      apply(await call());
    } catch (error) {
      await discardSnapshot();
      set({ error: (error as Error).message });
    }
  };
  const preview = async (call: () => Promise<CutPlaneResponse>) => {
    const plater = useApp.getState().plater;
    if (!plater) return;
    try {
      apply(await call());
    } catch (error) {
      set({ error: (error as Error).message });
    }
  };
  return {
    state: null,
    connectors: [],
    validation: null,
    editing: false,
    dragging: false,
    selected: [],
    settings: DEFAULT_CONNECTOR_SETTINGS,
    error: null,
    setError: (error) => set({ error }),
    open: async (object, instance) => {
      const plater = useApp.getState().plater;
      if (!plater) return;
      set({ error: null });
      const existing = await plater.cutPlane();
      const response =
        existing.state && existing.state.object === object && existing.state.instance === instance
          ? existing
          : await plater.cutPlaneOpen(object, instance);
      set({
        state: response.state,
        connectors: response.connectors,
        validation: response.validation,
        editing: false,
        selected: [],
      });
    },
    close: async () => {
      try {
        await useApp.getState().plater?.cutPlaneClose();
      } catch (error) {
        set({ error: (error as Error).message });
      }
      set({ state: null, connectors: [], validation: null, editing: false, selected: [] });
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
    resetCut: async () => {
      const plater = useApp.getState().plater;
      const { state, connectors } = get();
      if (!plater || !state) return;
      const initial = same(state.center, state.initialCenter) && state.rotationDegrees.every((value) => value === 0);
      const snapshot = !initial || connectors.length > 0;
      if (snapshot) takeSnapshot("Reset Cut", true);
      try {
        set({ error: null });
        let response = await plater.cutPlaneReset();
        if (connectors.length > 0) response = await plater.cutConnectorClear();
        apply(response);
        set({ selected: [] });
      } catch (error) {
        if (snapshot) await discardSnapshot();
        set({ error: (error as Error).message });
      }
    },
    grooveMetrics: async (frame, groove) => {
      const plater = useApp.getState().plater;
      if (!plater || !get().state) return null;
      try {
        return await plater.cutPlaneGrooveMetrics(frame, groove);
      } catch (error) {
        set({ error: (error as Error).message });
        return null;
      }
    },
    flip: async () => {
      if (!get().state) return;
      await run("Flip cut plane", () => useApp.getState().plater!.cutPlaneFlip());
    },
    togglePart: async (origin, direction) => {
      const plater = useApp.getState().plater;
      if (!plater || !get().state) return;
      try {
        set({ error: null });
        apply(await plater.cutPlaneTogglePart(origin, direction));
      } catch (error) {
        set({ error: (error as Error).message });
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
        apply(response);
      } catch (error) {
        await discardSnapshot();
        set({ error: (error as Error).message });
      }
    },
    startGesture: (name) => {
      if (get().dragging) return;
      set({ dragging: true });
      takeSnapshot(name, true);
    },
    complete: () => {
      set({ dragging: false });
    },
    setEditing: async (editing) => {
      set({ editing, selected: editing ? get().connectors.map(() => false) : [] });
    },
    setSettings: (settings) => set({ settings }),
    selectConnector: (index, mode) => {
      const selected = [...get().selected];
      if (index < 0 || index >= selected.length) return;
      if (mode === "replace") selected.fill(false);
      selected[index] = mode !== "remove";
      set({ selected });
    },
    selectAll: () => set({ selected: get().connectors.map(() => true) }),
    clearSelection: () => set({ selected: get().selected.map(() => false) }),
    setSelection: (selected) => set({ selected: reconcile(selected, get().connectors.length) }),
    connectorAdd: async (position, template) => {
      const plater = useApp.getState().plater;
      if (!plater) return;
      takeSnapshot("Add connector", true);
      try {
        set({ error: null });
        const response = await plater.cutConnectorAddWith(position, template);
        set({
          state: response.state,
          connectors: response.connectors,
          validation: response.validation,
          selected: response.connectors.map((_, index) => index === response.connectors.length - 1),
        });
      } catch (error) {
        await discardSnapshot();
        set({ error: (error as Error).message });
      }
    },
    connectorMove: (index, position) => preview(() => useApp.getState().plater!.cutConnectorMove(index, position)),
    connectorRemove: async (index) => {
      const plater = useApp.getState().plater;
      if (!plater) return;
      takeSnapshot("Delete connector", true);
      try {
        const response = await plater.cutConnectorRemove(index);
        const selected = get().selected.filter((_, at) => at !== index);
        apply(response);
        set({ selected: reconcile(selected, response.connectors.length) });
      } catch (error) {
        await discardSnapshot();
        set({ error: (error as Error).message });
      }
    },
    removeSelectedConnectors: async () => {
      const plater = useApp.getState().plater;
      const selected = get().selected;
      if (!plater || !get().state || !selected.some(Boolean)) return;
      takeSnapshot("Delete connector", true);
      try {
        let response: CutPlaneResponse | null = null;
        for (let index = selected.length - 1; index >= 0; index--) {
          if (selected[index]) response = await plater.cutConnectorRemove(index);
        }
        if (response) {
          apply(response);
          set({ selected: reconcile([], response.connectors.length) });
        }
      } catch (error) {
        await discardSnapshot();
        set({ error: (error as Error).message });
      }
    },
    connectorClear: async () => {
      await run("Remove connectors", () => useApp.getState().plater!.cutConnectorClear());
      set({ selected: [] });
    },
    cancelConnectors: async () => {
      const plater = useApp.getState().plater;
      if (!plater || !get().state) return;
      try {
        apply(await plater.cutConnectorClear());
        set({ selected: [] });
      } catch (error) {
        set({ error: (error as Error).message });
      }
    },
    replaceConnectors: async (connectors, snapshotName) => {
      const plater = useApp.getState().plater;
      if (!plater || !get().state) return;
      if (snapshotName) takeSnapshot(snapshotName, true);
      try {
        const response = await plater.cutConnectorsReplace(connectors);
        set({
          state: response.state,
          connectors: response.connectors,
          validation: response.validation,
          selected: reconcile(get().selected, response.connectors.length),
        });
      } catch (error) {
        if (snapshotName) await discardSnapshot();
        set({ error: (error as Error).message });
      }
    },
    updateSelected: async (edit, snapshotName) => {
      const connectors = get().connectors;
      const selected = get().selected;
      if (!selected.some(Boolean)) return;
      await get().replaceConnectors(
        connectors.map((connector, index) => (selected[index] ? edit(connector) : connector)),
        snapshotName,
      );
    },
  };
});

/** Reloads the frame after undo/redo restored the session snapshot. */
export async function refreshCutPlane() {
  const plater = useApp.getState().plater;
  if (!plater) return;
  try {
    const response = await plater.cutPlane();
    if (useApp.getState().plater !== plater) return;
    useCutPlane.setState({
      state: response.state,
      connectors: response.connectors,
      validation: response.validation,
      selected: reconcile(useCutPlane.getState().selected, response.connectors.length),
      ...(response.state ? {} : { editing: false, selected: [] }),
    });
  } catch (error) {
    useCutPlane.setState({ error: (error as Error).message });
  }
}

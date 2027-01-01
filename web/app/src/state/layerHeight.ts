import type { LayerHeightProfileEdit, PlaterSession, Scene, SceneObject } from "@ares-slicer/wasm";
import { create } from "zustand";
import { mixedSublayerWarningSuppressed } from "../shell/MixedSublayerDialog";
import { mixedSublayerEnabled } from "./layerRanges";
import { presetCatalog } from "./presetCatalog";
import { overrideTokens, profileSliceRequest } from "./presetSlice";
import { FROM_PROJECT } from "./projectPresets";
import { invalidatedSlices, useApp } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

export const SINKING_Z_THRESHOLD = -0.001;

interface LayerHeightToolState {
  open: boolean;
  openTool: () => void;
  closeTool: () => void;
  toggleTool: () => void;
}

export const useLayerHeightTool = create<LayerHeightToolState>((set) => ({
  open: false,
  openTool: () => set({ open: true }),
  closeTool: () => set({ open: false }),
  toggleTool: () => set((state) => ({ open: !state.open })),
}));

function transform(matrix: readonly number[], [x, y, z]: [number, number, number]): [number, number, number] {
  return [
    matrix[0]! * x + matrix[4]! * y + matrix[8]! * z + matrix[12]!,
    matrix[1]! * x + matrix[5]! * y + matrix[9]! * z + matrix[13]!,
    matrix[2]! * x + matrix[6]! * y + matrix[10]! * z + matrix[14]!,
  ];
}

function objectMaxZ(scene: Scene, object: SceneObject): number {
  let maximum = Number.NEGATIVE_INFINITY;
  for (const instance of object.instances) {
    for (const volume of object.volumes) {
      if (volume.type !== "ModelPart") continue;
      for (let index = 0; index < volume.vertexCount; index += 1) {
        const offset = (volume.vertexOffset + index) * 3;
        const local = transform(volume.matrix, [
          scene.positions[offset]!,
          scene.positions[offset + 1]!,
          scene.positions[offset + 2]!,
        ]);
        maximum = Math.max(maximum, transform(instance.matrix, local)[2]);
      }
    }
  }
  return maximum;
}

export function layerHeightAllowed(scene: Scene | null, objectId: number | null): boolean {
  if (!scene || objectId === null) return false;
  const object = scene.objects.find(({ id }) => id === objectId);
  return object !== undefined && objectMaxZ(scene, object) > SINKING_Z_THRESHOLD;
}

export function openLayerHeightTool() {
  const { scene, selectedObject } = useApp.getState();
  if (!layerHeightAllowed(scene, selectedObject)) return;
  if (mixedSublayerEnabled() && !mixedSublayerWarningSuppressed()) {
    useApp.setState({ mixedSublayerWarning: true });
  }
  useLayerHeightTool.setState({ open: true });
}

export function closeLayerHeightTool() {
  useLayerHeightTool.setState({ open: false });
}

export function toggleLayerHeightTool() {
  if (useLayerHeightTool.getState().open) closeLayerHeightTool();
  else openLayerHeightTool();
}

const snapshotNames = {
  adaptive: "Variable layer height - Adaptive",
  smooth: "Variable layer height - Smooth all",
  reset: "Variable layer height - Reset",
};

type Settings = Parameters<PlaterSession["editLayerHeightProfile"]>[2];
export type LayerHeightDialogEdit = Extract<LayerHeightProfileEdit, { op: "adaptive" | "smooth" }>;
export type LayerHeightReset = { run(): Promise<void> };
export type LayerHeightBrushStamp = Extract<LayerHeightProfileEdit, { op: "brushStamp" }>;

async function target() {
  const { plater, scene, selectedObject, file, overrides, presetSelection, processDraft } = useApp.getState();
  if (!plater || !file || !scene || selectedObject === null) return;
  let settings: Settings;
  if (presetSelection) {
    const { profiles, request } = await profileSliceRequest(scene, presetSelection, processDraft);
    settings = [await presetCatalog(), profiles, request];
  } else {
    const tokens = await overrideTokens(overrides);
    settings =
      file.kind === "stl-batch" || file.kind === "step" || file.kind === "model"
        ? tokens
        : [await presetCatalog(), FROM_PROJECT, { seed: 0, placement: "none", overrides: tokens }];
  }
  const isCurrent = () => {
    const current = useApp.getState();
    return (
      current.plater === plater &&
      current.scene === scene &&
      current.selectedObject === selectedObject &&
      current.overrides === overrides &&
      current.presetSelection === presetSelection &&
      current.processDraft === processDraft &&
      !current.loadingFile &&
      !current.arranging &&
      current.slice.status !== "slicing"
    );
  };
  const object = scene.objects.findIndex(({ id }) => id === selectedObject);
  if (object < 0 || !isCurrent()) return;
  return { plater, object, selectedObject, settings, isCurrent };
}

function invalidate(plater: PlaterSession) {
  useApp.setState((state) => (state.plater === plater ? invalidatedSlices(state.slice) : {}));
}

async function refreshVariableLayerFlags(plater: PlaterSession) {
  const refreshed = await plater.scene();
  if (useApp.getState().plater !== plater) return;
  const flags = new Map(refreshed.objects.map((object) => [object.id, object.hasVariableLayer === true]));
  useApp.setState((state) =>
    state.plater === plater && state.scene
      ? {
          scene: {
            ...state.scene,
            objects: state.scene.objects.map((object) => ({
              ...object,
              hasVariableLayer: flags.get(object.id) ?? false,
            })),
          },
        }
      : {},
  );
}

async function runProfileEdit(plater: PlaterSession, snapshot: string, run: () => Promise<unknown>) {
  takeSnapshot(snapshot);
  try {
    await run();
    await refreshVariableLayerFlags(plater);
    invalidate(plater);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

export async function editLayerHeightProfile(edit: LayerHeightDialogEdit) {
  const selected = await target();
  if (!selected) return;
  const { plater, object, settings } = selected;
  await runProfileEdit(plater, snapshotNames[edit.op], () => plater.editLayerHeightProfile(object, edit, settings));
}

export async function openLayerHeightBrush() {
  const selected = await target();
  if (!selected) return;
  const { plater, object, selectedObject, settings, isCurrent } = selected;
  const view = await plater.editLayerHeightProfile(object, { op: "brushStart" }, settings);
  const [top, nominal, maximum, fixed] = view;
  return {
    object: selectedObject,
    texture: () => plater.layerHeightBrushTexture(object),
    top,
    nominal,
    maximum,
    profile: view.subarray(4),
    reset:
      fixed === 0
        ? async () => {
            if (!isCurrent()) return;
            await runProfileEdit(plater, snapshotNames.reset, () =>
              plater.editLayerHeightProfile(object, { op: "reset" }, {}),
            );
          }
        : undefined,
    stamp: (edit: LayerHeightBrushStamp) => plater.editLayerHeightProfile(object, edit, {}),
    async accept() {
      if (!isCurrent()) {
        await this.discard();
        return;
      }
      await runProfileEdit(plater, "Variable layer height - Manual edit", () =>
        plater.editLayerHeightProfile(object, { op: "brushAccept" }, {}),
      );
    },
    async discard() {
      if (useApp.getState().plater === plater) await plater.editLayerHeightProfile(object, { op: "brushDiscard" }, {});
    },
  };
}

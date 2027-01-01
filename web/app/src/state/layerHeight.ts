import type { LayerHeightProfileEdit, PlaterSession } from "@ares-slicer/wasm";
import { create } from "zustand";
import { mixedSublayerWarningSuppressed } from "../shell/MixedSublayerDialog";
import { mixedSublayerEnabled } from "./layerRanges";
import { presetCatalog } from "./presetCatalog";
import { overrideTokens, profileSliceRequest } from "./presetSlice";
import { FROM_PROJECT } from "./projectPresets";
import { invalidatedSlices, useApp } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

interface LayerHeightToolState {
  open: boolean;
}

export const useLayerHeightTool = create<LayerHeightToolState>(() => ({
  open: false,
}));

export function openLayerHeightTool() {
  const { scene, selectedObject } = useApp.getState();
  const object = scene?.objects.find(({ id }) => id === selectedObject);
  if (object?.layerHeightAllowed !== true) return;
  if (mixedSublayerEnabled() && !mixedSublayerWarningSuppressed()) {
    useApp.setState({ mixedSublayerWarning: true });
  }
  useLayerHeightTool.setState({ open: true });
}

export function closeLayerHeightTool() {
  useLayerHeightTool.setState({ open: false });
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

function setVariableLayerFlag(plater: PlaterSession, objectId: number, hasVariableLayer: boolean) {
  useApp.setState((state) =>
    state.plater === plater && state.scene
      ? {
          scene: {
            ...state.scene,
            objects: state.scene.objects.map((object) =>
              object.id === objectId ? { ...object, hasVariableLayer } : object,
            ),
          },
        }
      : {},
  );
}

async function runProfileEdit(
  plater: PlaterSession,
  snapshot: string,
  objectId: number,
  run: () => Promise<{ hasVariableLayer: boolean }>,
) {
  takeSnapshot(snapshot);
  try {
    const result = await run();
    setVariableLayerFlag(plater, objectId, result.hasVariableLayer);
    invalidate(plater);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

export async function editLayerHeightProfile(edit: LayerHeightDialogEdit) {
  const selected = await target();
  if (!selected) return;
  const { plater, object, selectedObject, settings } = selected;
  await runProfileEdit(plater, snapshotNames[edit.op], selectedObject, () =>
    plater.editLayerHeightProfile(object, edit, settings),
  );
}

export async function openLayerHeightBrush() {
  const selected = await target();
  if (!selected) return;
  const { plater, object, selectedObject, settings, isCurrent } = selected;
  const { profile: view } = await plater.editLayerHeightProfile(object, { op: "brushStart" }, settings);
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
            await runProfileEdit(plater, snapshotNames.reset, selectedObject, () =>
              plater.editLayerHeightProfile(object, { op: "reset" }, {}),
            );
          }
        : undefined,
    stamp: async (edit: LayerHeightBrushStamp) => (await plater.editLayerHeightProfile(object, edit, {})).profile,
    async accept() {
      if (!isCurrent()) {
        await this.discard();
        return;
      }
      await runProfileEdit(plater, "Variable layer height - Manual edit", selectedObject, () =>
        plater.editLayerHeightProfile(object, { op: "brushAccept" }, {}),
      );
    },
    async discard() {
      if (useApp.getState().plater === plater) await plater.editLayerHeightProfile(object, { op: "brushDiscard" }, {});
    },
  };
}

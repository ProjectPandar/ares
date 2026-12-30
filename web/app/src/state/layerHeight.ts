import type { LayerHeightProfileEdit, PlaterSession } from "@ares-slicer/wasm";
import { presetCatalog } from "./presetCatalog";
import { overrideTokens, profileSliceRequest } from "./presetSlice";
import { FROM_PROJECT } from "./projectPresets";
import { invalidatedSlices, useApp } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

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

async function runProfileEdit(plater: PlaterSession, snapshot: string, run: () => Promise<unknown>) {
  takeSnapshot(snapshot);
  try {
    await run();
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

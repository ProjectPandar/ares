import type { LayerHeightProfileEdit, PlaterSession } from "@ares-slicer/wasm";
import { presetCatalog } from "./presetCatalog";
import { overrideTokens, profileSliceRequest } from "./presetSlice";
import { FROM_PROJECT } from "./projectPresets";
import { invalidatedSlices, useApp } from "./store";
import { takeSnapshot } from "./undoRedo";

const snapshotNames = {
  adaptive: "Variable layer height - Adaptive",
  smooth: "Variable layer height - Smooth all",
  reset: "Variable layer height - Reset",
} satisfies Record<LayerHeightProfileEdit["op"], string>;

type Settings = Parameters<PlaterSession["editLayerHeightProfile"]>[2];

export async function editLayerHeightProfile(edit: LayerHeightProfileEdit) {
  const { plater, scene, selectedObject, file, overrides, presetSelection, processDraft } = useApp.getState();
  if (!plater || !file || !scene || selectedObject === null) return;
  let settings: Settings = {};
  if (edit.op !== "reset") {
    if (presetSelection) {
      const { profiles, request } = await profileSliceRequest(scene, presetSelection, processDraft);
      settings = [await presetCatalog(), profiles, request];
    } else {
      const tokens = await overrideTokens(overrides);
      settings =
        file.kind === "stl-batch" || file.kind === "step"
          ? tokens
          : [await presetCatalog(), FROM_PROJECT, { seed: 0, placement: "none", overrides: tokens }];
    }
  }
  const current = useApp.getState();
  if (
    current.plater !== plater ||
    current.selectedObject !== selectedObject ||
    current.loadingFile ||
    current.arranging ||
    current.slice.status === "slicing"
  )
    return;
  const object = current.scene!.objects.findIndex(({ id }) => id === selectedObject);
  if (object < 0) return;
  takeSnapshot(snapshotNames[edit.op]);
  await plater.editLayerHeightProfile(object, edit, settings);
  useApp.setState((state) => (state.plater === plater ? invalidatedSlices(state.slice) : {}));
}

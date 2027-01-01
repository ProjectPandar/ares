import { mixedSublayerWarningSuppressed } from "../shell/MixedSublayerDialog";
import { applyLayout } from "./plates";
import { useApp } from "./store";
import { tabValues } from "./typedSettings";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

export type LayerRangeSelection =
  { object: number; kind: "root" } | { object: number; kind: "range"; min: number; max: number };

export type LayerRangeHint = {
  object: number;
  min: number;
  max: number;
  type: "min" | "max" | "none";
};

export const resetLayerRangeState = {
  layerRangeSelection: null,
  layerRangeHint: null,
} as const;

export const clearedLayerRangeSelection = { layerRangeSelection: null, layerRangeHint: null } as const;

export function selectObjectState(id: number | null) {
  return {
    selectedObject: id,
    selectedInstance: null,
    filamentSelection: id === null ? [] : [{ object: id }],
    objectInfoLoad: null,
    ...clearedLayerRangeSelection,
    optionJump: null,
  };
}

function objectIndex(id: number) {
  return useApp.getState().scene?.objects.findIndex((object) => object.id === id) ?? -1;
}

export function selectLayerRangeRoot(objectId: number) {
  useApp.setState({
    layerRangeSelection: { object: objectId, kind: "root" },
    layerRangeHint: null,
    selectedObject: objectId,
    selectedInstance: null,
    filamentSelection: [],
    optionJump: null,
  });
}

export function selectLayerRange(objectId: number, min: number, max: number) {
  useApp.setState((state) => ({
    layerRangeSelection: { object: objectId, kind: "range", min, max },
    layerRangeHint: { object: objectId, min, max, type: "none" },
    selectedObject: objectId,
    selectedInstance: null,
    filamentSelection: [],
    optionJump: null,
    gizmoReset: state.gizmoReset + 1,
  }));
}

export function focusLayerRangeEditor(type: "min" | "max") {
  const selection = useApp.getState().layerRangeSelection;
  if (selection?.kind !== "range") return;
  useApp.setState((state) => ({
    layerRangeHint: { object: selection.object, min: selection.min, max: selection.max, type },
    gizmoReset: state.gizmoReset + 1,
  }));
}

/** `GLCanvas3D::handle_sidebar_focus_event("", false)` (GUI_ObjectList.cpp:1329,3510,4063). */
export function clearLayerRangeHint() {
  if (useApp.getState().layerRangeHint) useApp.setState({ layerRangeHint: null });
}

/** Object menu Add -> Height Range Modifier (`ObjectList::layers_editing`). */
export function mixedSublayerEnabled() {
  const { scene, typedSettings, overrides, processDraft } = useApp.getState();
  const settings = scene?.settings;
  if (!settings) return false;
  const values = typedSettings ? tabValues(settings, typedSettings, "process") : settings.process;
  const value =
    overrides.enable_mixed_color_sublayer ??
    processDraft.enable_mixed_color_sublayer ??
    values.enable_mixed_color_sublayer;
  return value === true || value === 1 || value === "1" || value === "true";
}

export async function addHeightRangeModifier(objectId: number) {
  const { plater, scene, currentPlate, slice } = useApp.getState();
  const index = objectIndex(objectId);
  if (!plater || index < 0 || slice.status === "slicing") return;
  if (mixedSublayerEnabled() && !mixedSublayerWarningSuppressed()) {
    useApp.setState({ mixedSublayerWarning: true });
  }
  const empty = (scene!.objects[index].layerConfigRanges?.length ?? 0) === 0;
  if (empty) takeSnapshot("Add layers");
  try {
    const layout = await plater.layersEditing(index);
    if (useApp.getState().plater !== plater) return;
    if (empty) applyLayout(layout, currentPlate);
    selectLayerRangeRoot(objectId);
  } catch (error) {
    if (empty && useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

/** Range panel Min/Max field edit: core's bounds rule, then `edit_layer_range` with snapshot `""`. */
export async function editLayerRangeBound(
  objectId: number,
  range: { min: number; max: number },
  side: "min" | "max",
  value: number,
  dontUpdateUi = false,
): Promise<{ min: number; max: number } | null> {
  const { plater, currentPlate, slice } = useApp.getState();
  const index = objectIndex(objectId);
  if (!plater || index < 0 || slice.status === "slicing") return null;
  const next = await plater.planLayerRangeBoundEdit(range, side, value);
  if (useApp.getState().plater !== plater || !next) return null;
  const result = { min: next[0], max: next[1] };
  takeSnapshot("");
  try {
    const layout = await plater.editLayerRangeBounds(index, range.min, range.max, result.min, result.max);
    if (useApp.getState().plater !== plater) return result;
    applyLayout(layout, currentPlate);
    const selection = useApp.getState().layerRangeSelection;
    if (
      !dontUpdateUi &&
      selection?.kind === "range" &&
      selection.object === objectId &&
      selection.min === range.min &&
      selection.max === range.max
    ) {
      const hint = useApp.getState().layerRangeHint;
      useApp.setState({
        layerRangeSelection: { object: objectId, kind: "range", ...result },
        layerRangeHint:
          hint && hint.object === objectId && hint.min === range.min && hint.max === range.max
            ? { ...hint, ...result }
            : null,
      });
    }
    return result;
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

/** Range panel + button (`add_layer_range_after_current`; snapshot `""` only when it will add). */
export async function addLayerRangeAfterCurrent(objectId: number, range: { min: number; max: number }) {
  const { plater, currentPlate, slice } = useApp.getState();
  const index = objectIndex(objectId);
  if (!plater || index < 0 || slice.status === "slicing") return;
  const canAdd = await plater.canAddLayerRangeAfterCurrent(index, range.min, range.max);
  if (useApp.getState().plater !== plater || !canAdd) return;
  takeSnapshot("");
  try {
    const layout = await plater.addLayerRangeAfterCurrent(index, range.min, range.max);
    if (useApp.getState().plater !== plater) return;
    applyLayout(layout, currentPlate);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

/** Range panel - button (`del_layer_range`; one `"Remove height range"` snapshot). */
export async function removeLayerRange(objectId: number, range: { min: number; max: number }) {
  const { plater, currentPlate, slice } = useApp.getState();
  const index = objectIndex(objectId);
  if (!plater || index < 0 || slice.status === "slicing") return;
  const object = useApp.getState().scene!.objects[index];
  if (!object.layerConfigRanges?.some((item) => item.minZ === range.min && item.maxZ === range.max)) return;
  takeSnapshot("Remove height range");
  try {
    const layout = await plater.deleteLayerRange(index, range.min, range.max);
    if (useApp.getState().plater !== plater) return;
    applyLayout(layout, currentPlate);
    const remaining = layout.objects.find((item) => item.id === objectId)?.layerConfigRanges?.length ?? 0;
    if (remaining === 0) {
      useApp.setState({
        layerRangeSelection: null,
        layerRangeHint: null,
        selectedObject: objectId,
        selectedInstance: null,
        filamentSelection: [{ object: objectId }],
      });
    } else {
      const selection = useApp.getState().layerRangeSelection;
      if (selection?.kind === "range" && selection.min === range.min && selection.max === range.max)
        selectLayerRangeRoot(objectId);
    }
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

/** Delete/Backspace on the selected layer or Layers root (root clear takes no snapshot). */
export async function deleteLayerRangeSelection() {
  const { plater, currentPlate, slice, layerRangeSelection } = useApp.getState();
  if (!plater || !layerRangeSelection || slice.status === "slicing") return;
  const index = objectIndex(layerRangeSelection.object);
  if (index < 0) return;
  if (layerRangeSelection.kind === "root") {
    const layout = await plater.deleteAllLayerRanges(index);
    if (useApp.getState().plater !== plater) return;
    applyLayout(layout, currentPlate);
    useApp.setState({
      layerRangeSelection: null,
      layerRangeHint: null,
      selectedObject: layerRangeSelection.object,
      selectedInstance: null,
      filamentSelection: [{ object: layerRangeSelection.object }],
    });
    return;
  }
  await removeLayerRange(layerRangeSelection.object, { min: layerRangeSelection.min, max: layerRangeSelection.max });
}

/** Copy selected ranges (`copy_layers_to_clipboard`; no snapshot). */
export async function copyLayerRanges() {
  const { plater, slice, layerRangeSelection } = useApp.getState();
  if (!plater || !layerRangeSelection || slice.status === "slicing") return;
  const index = objectIndex(layerRangeSelection.object);
  if (index < 0) return;
  const ranges =
    layerRangeSelection.kind === "range"
      ? ([[layerRangeSelection.min, layerRangeSelection.max]] as [number, number][])
      : undefined;
  const previous = useApp.getState().clipboardKind;
  useApp.setState({ clipboardKind: "ranges" });
  try {
    await plater.copyLayerRanges(index, ranges);
  } catch (error) {
    if (useApp.getState().plater === plater && useApp.getState().clipboardKind === "ranges")
      useApp.setState({ clipboardKind: previous });
    throw error;
  }
}

/** `Plater::cut_selection_to_clipboard`: snapshot, then only copy the selected ranges. */
export async function cutLayerRanges() {
  const state = useApp.getState();
  if (!state.plater || !state.layerRangeSelection || state.slice.status === "slicing") return;
  takeSnapshot("Cut Selected Objects");
  await copyLayerRanges();
}

/** Paste ranges onto the selected object/layer (`Plater::paste_from_clipboard`; one snapshot). */
export async function pasteLayerRanges() {
  const { plater, slice, clipboardKind } = useApp.getState();
  if (!plater || clipboardKind !== "ranges" || slice.status === "slicing") return;
  takeSnapshot("Paste From Clipboard");
  const { layerRangeSelection, selectedObject } = useApp.getState();
  const objectId = layerRangeSelection?.object ?? selectedObject;
  if (objectId === null) return;
  const index = objectIndex(objectId);
  if (index < 0) return;
  const layout = await plater.pasteLayerRanges(index);
  if (useApp.getState().plater !== plater) return;
  applyLayout(layout, useApp.getState().currentPlate);
  selectLayerRangeRoot(objectId);
}

export function canCopyLayerRanges() {
  const state = useApp.getState();
  return state.plater !== null && state.layerRangeSelection !== null && state.slice.status !== "slicing";
}

export function canPasteLayerRanges() {
  const state = useApp.getState();
  return state.plater !== null && state.clipboardKind === "ranges" && state.slice.status !== "slicing";
}

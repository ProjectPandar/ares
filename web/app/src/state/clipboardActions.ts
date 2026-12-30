import { canCopyObjects, canPasteClipboard, copyObjects, cutObjects, pasteClipboard } from "./clipboard";
import {
  canCopyLayerRanges,
  canPasteLayerRanges,
  copyLayerRanges,
  cutLayerRanges,
  pasteLayerRanges,
} from "./layerRanges";
import { useApp } from "./store";

/** Current selection picks Copy/Cut target; what was copied last picks Paste (`Plater.cpp:22571-22600`). */
export const copySelection = () => (useApp.getState().layerRangeSelection ? copyLayerRanges() : copyObjects());

export const cutSelection = () => (useApp.getState().layerRangeSelection ? cutLayerRanges() : cutObjects());

export const pasteSelection = () =>
  useApp.getState().clipboardKind === "ranges" ? pasteLayerRanges() : pasteClipboard();

export function canCopySelection(state = useApp.getState()) {
  return state.layerRangeSelection ? canCopyLayerRanges() : canCopyObjects(state);
}

export function canPasteSelection(state = useApp.getState()) {
  return state.clipboardKind === "ranges" ? canPasteLayerRanges() : canPasteClipboard(state);
}

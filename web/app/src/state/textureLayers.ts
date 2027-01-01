import { DEFAULT_TEXTURE_PICTURE } from "../viewport/texturePictures";
import { applyLayout } from "./plates";
import { useApp } from "./store";
import { cancelTexturePreview, fetchLibraryTexture, refreshTextureState } from "./textureDisplacement";
import { useTexturePanel } from "./texturePanelState";
import { showToolError } from "./toolError";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

export async function selectTextureLayer(object: number, slot: number) {
  const state = useTexturePanel.getState();
  if (state.activeSlot === slot) return;
  const { plater } = useApp.getState();
  if (!plater || !state.options) return;
  cancelTexturePreview();
  useTexturePanel.setState(({ pictures }) => ({ activeSlot: slot, pictureUrl: pictures[slot] ?? null }));
  await plater.setTextureOptions(object, { ...state.options, active_slot: slot });
}

export async function addTextureLayerAction(object: number) {
  const state = useTexturePanel.getState();
  if (state.layers.length >= 8) {
    showToolError("Maximum number of texture displacement layers reached.");
    return;
  }
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  cancelTexturePreview();
  takeSnapshot("Add texture displacement layer", true);
  try {
    const texture = await fetchLibraryTexture(DEFAULT_TEXTURE_PICTURE);
    const layout = await plater.addTextureLayer(object, texture);
    if (useApp.getState().plater !== plater) return;
    applyLayout(layout, currentPlate);
    await refreshTextureState(object);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

export async function moveTextureLayerAction(object: number, slot: number, toIndex: number) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  cancelTexturePreview();
  takeSnapshot("Reorder texture displacement layers", true);
  try {
    const layout = await plater.moveTextureLayer(object, slot, toIndex);
    if (useApp.getState().plater !== plater) return;
    applyLayout(layout, currentPlate);
    await refreshTextureState(object);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

export async function removeTextureLayerAction(object: number, slot: number) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  cancelTexturePreview();
  takeSnapshot("Remove texture displacement layer", true);
  try {
    const layout = await plater.removeTextureLayer(object, slot);
    if (useApp.getState().plater !== plater) return;
    applyLayout(layout, currentPlate);
    await refreshTextureState(object);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

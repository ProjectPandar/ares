import type { TextureLayerJson } from "@ares-slicer/wasm";
import { DEFAULT_TEXTURE_PICTURE } from "../viewport/texturePictures";
import { applyLayout } from "./plates";
import { useApp } from "./store";
import { cancelTexturePreview, fetchLibraryTexture, refreshTextureState, useTexturePanel } from "./textureDisplacement";
import { showToolError } from "./toolError";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

let pictureObjectUrls: Record<number, string> = {};
let picturePaths: Record<number, string> = {};

export function revokePictures() {
  for (const url of Object.values(pictureObjectUrls)) URL.revokeObjectURL(url);
  pictureObjectUrls = {};
  picturePaths = {};
}

/** Loads only the slots whose picture path changed; unchanged slots keep their object URL. */
export async function refreshPictures(object: number, layers: TextureLayerJson[]) {
  const { plater } = useApp.getState();
  if (!plater) {
    revokePictures();
    useTexturePanel.setState({ pictures: {}, pictureUrl: null });
    return;
  }
  const urls: Record<number, string> = {};
  const paths: Record<number, string> = {};
  for (const layer of layers) {
    const kept = picturePaths[layer.slot] === layer.path;
    if (kept) {
      paths[layer.slot] = layer.path;
      if (pictureObjectUrls[layer.slot]) urls[layer.slot] = pictureObjectUrls[layer.slot]!;
      continue;
    }
    const bytes = await plater.texturePicture(object, layer.slot);
    if (useTexturePanel.getState().object !== object) {
      for (const [slot, url] of Object.entries(urls)) {
        if (pictureObjectUrls[Number(slot)] !== url) URL.revokeObjectURL(url);
      }
      return;
    }
    paths[layer.slot] = layer.path;
    if (bytes && bytes.length > 0)
      urls[layer.slot] = URL.createObjectURL(new Blob([bytes as BlobPart], { type: "image/png" }));
  }
  for (const [slot, url] of Object.entries(pictureObjectUrls)) {
    if (urls[Number(slot)] !== url) URL.revokeObjectURL(url);
  }
  pictureObjectUrls = urls;
  picturePaths = paths;
  const active = useTexturePanel.getState().activeSlot;
  useTexturePanel.setState({ pictures: urls, pictureUrl: urls[active] ?? null });
}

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

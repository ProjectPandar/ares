import type { TextureLayerJson, TextureLibraryAsset, TextureOptionsJson } from "@ares-slicer/wasm";
import { create } from "zustand";
import type { PaintPressTarget } from "../viewport/paintedVolumes";
import { DEFAULT_TEXTURE_PICTURE, texturePicturePath, texturePictureUrl } from "../viewport/texturePictures";
import { applyLayout } from "./plates";
import { useApp } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

export type TextureBrushTool = "circle" | "sphere";

/** The texture-displacement brush: Paint/Erase, Brush with Circle or Sphere, and its radius in mm. */
export const useTextureBrush = create<{
  eraseMode: boolean;
  tool: TextureBrushTool;
  radius: number;
}>(() => ({ eraseMode: false, tool: "circle", radius: 1 }));

interface TexturePanelState {
  object: number | null;
  options: TextureOptionsJson | null;
  layers: TextureLayerJson[];
  activeSlot: number;
  pictureUrl: string | null;
  loading: boolean;
  baking: boolean;
  progress: number | null;
}

export const useTexturePanel = create<TexturePanelState>(() => ({
  object: null,
  options: null,
  layers: [],
  activeSlot: 0,
  pictureUrl: null,
  loading: false,
  baking: false,
  progress: null,
}));

let activeCancel: Int32Array | null = null;
let pictureObjectUrl: string | null = null;

function setPictureUrl(url: string | null) {
  if (pictureObjectUrl && pictureObjectUrl !== url) URL.revokeObjectURL(pictureObjectUrl);
  pictureObjectUrl = url;
  useTexturePanel.setState({ pictureUrl: url });
}

export function releaseTexturePanel() {
  setPictureUrl(null);
  useTexturePanel.setState({
    object: null,
    options: null,
    layers: [],
    activeSlot: 0,
    loading: false,
    baking: false,
    progress: null,
  });
}

async function refreshPicture(object: number, slot: number, layers: TextureLayerJson[]) {
  const layer = layers.find((candidate) => candidate.slot === slot);
  const { plater } = useApp.getState();
  if (!layer || !plater) {
    setPictureUrl(null);
    return;
  }
  const bytes = await plater.texturePicture(object, slot);
  if (useTexturePanel.getState().object !== object || useTexturePanel.getState().activeSlot !== slot) return;
  if (!bytes || bytes.length === 0) {
    setPictureUrl(null);
    return;
  }
  const blob = new Blob([bytes as BlobPart], { type: "image/png" });
  setPictureUrl(URL.createObjectURL(blob));
}

export async function refreshTextureState(object: number) {
  const { plater } = useApp.getState();
  if (!plater) return;
  const state = await plater.textureDisplacement(object);
  if (useTexturePanel.getState().object !== object) return;
  const stored = state.options.active_slot;
  const activeSlot = state.layers.some((layer) => layer.slot === stored) ? stored : (state.layers[0]?.slot ?? 0);
  useTexturePanel.setState({
    options: state.options,
    layers: state.layers,
    activeSlot,
    loading: false,
  });
  await refreshPicture(object, activeSlot, state.layers);
}

export async function fetchLibraryTexture(name: string): Promise<TextureLibraryAsset> {
  const response = await fetch(texturePictureUrl(name));
  if (!response.ok) throw new Error("Could not load the selected texture.");
  return {
    name,
    path: texturePicturePath(name),
    imageData: new Uint8Array(await response.arrayBuffer()),
  };
}

/** Opens the tool on `object`: restores the stored layers, adding the first layer when the stack is empty. */
export async function openTexturePanel(object: number) {
  useTexturePanel.setState({
    object,
    options: null,
    layers: [],
    activeSlot: 0,
    loading: true,
    baking: false,
    progress: null,
  });
  setPictureUrl(null);
  await refreshTextureState(object);
  const { layers } = useTexturePanel.getState();
  if (layers.length > 0) return;
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  const texture = await fetchLibraryTexture(DEFAULT_TEXTURE_PICTURE);
  if (useTexturePanel.getState().object !== object) return;
  takeSnapshot("Add texture displacement layer", true);
  try {
    const layout = await plater.addTextureLayer(object, texture);
    if (useApp.getState().plater !== plater) return;
    applyLayout(layout, currentPlate);
    await refreshTextureState(object);
  } catch (error) {
    await discardSnapshot();
    throw error;
  }
}

export async function setTexturePicture(object: number, slot: number, asset: TextureLibraryAsset, custom = false) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  takeSnapshot("Change texture displacement texture", true);
  try {
    const layout = custom
      ? await plater.importCustomTexture(object, slot, asset)
      : await plater.setTextureLayerTexture(object, slot, asset);
    if (useApp.getState().plater !== plater) return;
    applyLayout(layout, currentPlate);
    await refreshTextureState(object);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

/** Converts a user picture (PNG/JPG/BMP) to an opaque PNG; the file stays in the project, not a library. */
export async function imageFileToTexture(file: File): Promise<TextureLibraryAsset> {
  const bitmap = await createImageBitmap(file);
  try {
    const canvas = document.createElement("canvas");
    canvas.width = bitmap.width;
    canvas.height = bitmap.height;
    const context = canvas.getContext("2d");
    if (!context) throw new Error("Failed to prepare the texture for use.");
    context.drawImage(bitmap, 0, 0);
    const image = context.getImageData(0, 0, canvas.width, canvas.height);
    for (let index = 3; index < image.data.length; index += 4) image.data[index] = 255;
    context.putImageData(image, 0, 0);
    const blob = await new Promise<Blob>((resolve, reject) =>
      canvas.toBlob(
        (result) => (result ? resolve(result) : reject(new Error("Failed to prepare the texture for use."))),
        "image/png",
      ),
    );
    return {
      name: file.name.replace(/\.[^.]+$/, ""),
      path: file.name,
      imageData: new Uint8Array(await blob.arrayBuffer()),
    };
  } finally {
    bitmap.close();
  }
}

export async function updateTextureLayer(object: number, layer: TextureLayerJson) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  useTexturePanel.setState(({ layers }) => ({
    layers: layers.map((candidate) => (candidate.slot === layer.slot ? layer : candidate)),
  }));
  try {
    const layout = await plater.setTextureLayerSettings(object, layer);
    if (useApp.getState().plater === plater) applyLayout(layout, currentPlate);
  } catch (error) {
    await refreshTextureState(object).catch(() => undefined);
    throw error;
  }
}

export async function updateTextureOptions(object: number, options: TextureOptionsJson) {
  const { plater } = useApp.getState();
  if (!plater) return;
  useTexturePanel.setState({ options });
  await plater.setTextureOptions(object, options);
}

export async function selectWholeTexture(object: number, slot: number) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  takeSnapshot("Select whole model for texture displacement", true);
  try {
    const layout = await plater.selectWholeModelTexture(object, slot);
    if (useApp.getState().plater === plater) applyLayout(layout, currentPlate);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

export async function eraseWholeTexture(object: number, slot: number) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  takeSnapshot("Reset texture displacement selection", true);
  try {
    const layout = await plater.eraseWholeModelTexture(object, slot);
    if (useApp.getState().plater === plater) applyLayout(layout, currentPlate);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

export function textureErasing(target: PaintPressTarget): boolean {
  const brush = useTextureBrush.getState();
  return target.erase || brush.eraseMode !== (target.button === 2);
}

export async function paintTexturePress(target: PaintPressTarget) {
  const { plater } = useApp.getState();
  if (!plater) return undefined;
  const brush = useTextureBrush.getState();
  const slot = useTexturePanel.getState().activeSlot;
  return plater.paintFacets(
    target.object,
    target.volume,
    "texture",
    {
      triangle: target.triangle,
      hit: target.hit,
      tool: brush.tool,
      state: textureErasing(target) ? 0 : 1,
      instance: target.instance,
      camera: target.camera,
      radius: brush.radius,
      smartFillAngle: 30,
      overhangThresholdDeg: 0,
      upDirection: [0, 0, 1],
      samples: target.samples?.map((sample) => ({
        volume: sample.volume,
        triangle: sample.triangle,
        hit: sample.hit,
      })),
    },
    slot,
  );
}

export async function releaseTexturePaint(object: number, erasing: boolean) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  const slot = useTexturePanel.getState().activeSlot;
  takeSnapshot(erasing ? "Erase texture displacement paint" : "Paint texture displacement", true);
  const layout = await plater.releasePaint(object, "texture", slot);
  if (useApp.getState().plater === plater) applyLayout(layout, currentPlate);
}

export async function bakeTextureDisplacement(object: number) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  takeSnapshot("Bake texture displacement", true);
  const cancel = new Int32Array(new SharedArrayBuffer(4));
  activeCancel = cancel;
  useTexturePanel.setState({ baking: true, progress: 0 });
  try {
    const { outcome, layout } = await plater.bakeTextureDisplacement(object, cancel, (status) => {
      if (useTexturePanel.getState().object === object) useTexturePanel.setState({ progress: status.percent });
    });
    if (useApp.getState().plater !== plater) return;
    if (outcome.canceled) {
      await discardSnapshot();
      useTexturePanel.setState({ baking: false, progress: null });
      return;
    }
    const refreshed = await plater.scene();
    if (useApp.getState().plater !== plater) return;
    applyLayout(layout, currentPlate, refreshed.objects, refreshed);
    await refreshTextureState(object);
    useTexturePanel.setState({ baking: false, progress: null });
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    useTexturePanel.setState({ baking: false, progress: null });
    throw error;
  } finally {
    activeCancel = null;
  }
}

export function stopTextureBake() {
  if (activeCancel) Atomics.store(activeCancel, 0, 1);
}

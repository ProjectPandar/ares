import type { TextureLayerJson, TextureLibraryAsset, TextureOptionsJson, TexturePreview } from "@ares-slicer/wasm";
import { create } from "zustand";
import type { PaintPressTarget } from "../viewport/paintedVolumes";
import { DEFAULT_TEXTURE_PICTURE, texturePicturePath, texturePictureUrl } from "../viewport/texturePictures";
import { applyLayout } from "./plates";
import { useApp } from "./store";
import { showToolError } from "./toolError";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

export type TextureBrushTool = "circle" | "sphere";

/** The texture-displacement brush: Paint/Erase, Brush with Circle or Sphere, and its radius in mm. */
export const useTextureBrush = create<{
  eraseMode: boolean;
  tool: TextureBrushTool;
  radius: number;
}>(() => ({ eraseMode: false, tool: "circle", radius: 1 }));

export type TextureView = "normal" | "fast";

export interface TextureFastHeight {
  width: number;
  height: number;
  data: Uint8Array;
  center?: [number, number, number];
  axis?: [number, number, number];
}

interface TexturePanelState {
  object: number | null;
  options: TextureOptionsJson | null;
  layers: TextureLayerJson[];
  activeSlot: number;
  pictureUrl: string | null;
  pictures: Record<number, string>;
  loading: boolean;
  baking: boolean;
  progress: number | null;
  view: TextureView;
  auto: boolean;
  preview: TexturePreview | null;
  previewing: boolean;
  height: TextureFastHeight | null;
  holdPreview: boolean;
  previewKick: number;
}

export const useTexturePanel = create<TexturePanelState>(() => ({
  object: null,
  options: null,
  layers: [],
  activeSlot: 0,
  pictureUrl: null,
  pictures: {},
  loading: false,
  baking: false,
  progress: null,
  view: "normal",
  auto: true,
  preview: null,
  previewing: false,
  height: null,
  holdPreview: false,
  previewKick: 0,
}));

let activeCancel: Int32Array | null = null;
let previewCancel: Int32Array | null = null;
let previewGeneration = 0;
let heightRequest = 0;
let pictureObjectUrls: Record<number, string> = {};

function revokePictures() {
  for (const url of Object.values(pictureObjectUrls)) URL.revokeObjectURL(url);
  pictureObjectUrls = {};
}

async function refreshPictures(object: number, layers: TextureLayerJson[]) {
  const { plater } = useApp.getState();
  if (!plater) {
    revokePictures();
    useTexturePanel.setState({ pictures: {}, pictureUrl: null });
    return;
  }
  const urls: Record<number, string> = {};
  for (const layer of layers) {
    const bytes = await plater.texturePicture(object, layer.slot);
    if (useTexturePanel.getState().object !== object) {
      for (const url of Object.values(urls)) URL.revokeObjectURL(url);
      return;
    }
    if (bytes && bytes.length > 0)
      urls[layer.slot] = URL.createObjectURL(new Blob([bytes as BlobPart], { type: "image/png" }));
  }
  revokePictures();
  pictureObjectUrls = urls;
  const active = useTexturePanel.getState().activeSlot;
  useTexturePanel.setState({ pictures: urls, pictureUrl: urls[active] ?? null });
}

export function cancelTexturePreview() {
  if (previewCancel) {
    Atomics.store(previewCancel, 0, 1);
    previewCancel = null;
  }
  previewGeneration += 1;
  if (useTexturePanel.getState().previewing) useTexturePanel.setState({ previewing: false });
}

export function releaseTexturePanel() {
  cancelTexturePreview();
  heightRequest += 1;
  revokePictures();
  useTexturePanel.setState({
    object: null,
    options: null,
    layers: [],
    activeSlot: 0,
    loading: false,
    baking: false,
    progress: null,
    view: "normal",
    auto: true,
    preview: null,
    previewing: false,
    height: null,
    holdPreview: false,
    previewKick: 0,
  });
}

export async function refreshTextureHeight(object: number, slot: number) {
  const { plater } = useApp.getState();
  const request = ++heightRequest;
  if (!plater) {
    useTexturePanel.setState({ height: null });
    return;
  }
  const [bytes, frame] = await Promise.all([
    plater.textureLayerImage(object, slot, false),
    plater.textureLayerFrame(object, slot),
  ]);
  if (
    request !== heightRequest ||
    useTexturePanel.getState().object !== object ||
    useTexturePanel.getState().activeSlot !== slot
  )
    return;
  if (bytes.length <= 8) {
    useTexturePanel.setState({ height: null });
    return;
  }
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const width = view.getUint32(0, true);
  const height = view.getUint32(4, true);
  useTexturePanel.setState({
    height: { width, height, data: bytes.slice(8), center: frame.center, axis: frame.axis },
  });
}

/** Holds preview rebuilds while a field is being dragged with Auto off; releasing kicks one rebuild. */
export function beginTextureFieldEdit() {
  if (!useTexturePanel.getState().auto) useTexturePanel.setState({ holdPreview: true });
}

export function kickTexturePreview() {
  useTexturePanel.setState((state) => ({ previewKick: state.previewKick + 1 }));
}

/** The Normal preview's displaced meshes; a new request cancels the one in flight first. */
export async function requestTexturePreview(object: number) {
  const { plater } = useApp.getState();
  const panel = useTexturePanel.getState();
  if (!plater || panel.object !== object) return;
  cancelTexturePreview();
  const generation = previewGeneration;
  const cancel = new Int32Array(new SharedArrayBuffer(4));
  previewCancel = cancel;
  useTexturePanel.setState({ previewing: true });
  try {
    const preview = await plater.previewTextureDisplacement(object, cancel);
    if (generation !== previewGeneration || useTexturePanel.getState().object !== object) return;
    if (preview.canceled) return;
    useTexturePanel.setState({ preview: preview.parts.length > 0 ? preview : null, previewing: false });
  } catch (error) {
    if (generation === previewGeneration) useTexturePanel.setState({ previewing: false });
    throw error;
  } finally {
    if (previewCancel === cancel) previewCancel = null;
  }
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
  await refreshPictures(object, state.layers);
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
    preview: null,
    previewing: false,
    height: null,
    holdPreview: false,
    previewKick: 0,
  });
  revokePictures();
  useTexturePanel.setState({ pictures: {}, pictureUrl: null });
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
  cancelTexturePreview();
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
  cancelTexturePreview();
  useTexturePanel.setState(({ layers }) => ({
    layers: layers.map((candidate) => (candidate.slot === layer.slot ? layer : candidate)),
  }));
  try {
    const layout = await plater.setTextureLayerSettings(object, layer);
    if (useApp.getState().plater !== plater) return;
    applyLayout(layout, currentPlate);
  } catch (error) {
    try {
      await refreshTextureState(object);
    } catch (refreshError) {
      showToolError(refreshError);
    }
    throw error;
  }
}

export async function updateTextureOptions(object: number, options: TextureOptionsJson) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  cancelTexturePreview();
  useTexturePanel.setState({ options });
  const layout = await plater.setTextureOptions(object, options);
  if (useApp.getState().plater === plater) applyLayout(layout, currentPlate);
}

export async function selectWholeTexture(object: number, slot: number) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  cancelTexturePreview();
  takeSnapshot("Select whole model for texture displacement", true);
  try {
    const layout = await plater.selectWholeModelTexture(object, slot);
    if (useApp.getState().plater !== plater) return;
    applyLayout(layout, currentPlate);
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

export async function eraseWholeTexture(object: number, slot: number) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  cancelTexturePreview();
  takeSnapshot("Reset texture displacement selection", true);
  try {
    const layout = await plater.eraseWholeModelTexture(object, slot);
    if (useApp.getState().plater !== plater) return;
    applyLayout(layout, currentPlate);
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
  cancelTexturePreview();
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
  cancelTexturePreview();
  const slot = useTexturePanel.getState().activeSlot;
  takeSnapshot(erasing ? "Erase texture displacement paint" : "Paint texture displacement", true);
  const layout = await plater.releasePaint(object, "texture", slot);
  if (useApp.getState().plater !== plater) return;
  applyLayout(layout, currentPlate);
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

export async function bakeTextureDisplacement(object: number) {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return;
  cancelTexturePreview();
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
    useTexturePanel.setState({ baking: false, progress: null, preview: null });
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

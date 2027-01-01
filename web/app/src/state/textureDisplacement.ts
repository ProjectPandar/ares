import type { SceneObject, TextureLayerJson, TextureLibraryAsset, TextureOptionsJson } from "@ares-slicer/wasm";
import type { PaintPressTarget } from "../viewport/paintedVolumes";
import { DEFAULT_TEXTURE_PICTURE, texturePicturePath, texturePictureUrl } from "../viewport/texturePictures";
import { applyLayout } from "./plates";
import { refreshPictures, revokePictures, useTextureBrush, useTexturePanel } from "./texturePanelState";
import { useApp } from "./store";
import { showToolError } from "./toolError";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

let activeCancel: Int32Array | null = null;
let previewCancel: Int32Array | null = null;
let previewGeneration = 0;
let heightRequest = 0;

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
    pictures: {},
    layerHasColor: {},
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

function parseTextureImage(bytes: Uint8Array) {
  if (bytes.length <= 8) return null;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  return { width: view.getUint32(0, true), height: view.getUint32(4, true), data: bytes.slice(8) };
}

export async function refreshTextureHeight(object: number, slot: number, colorEnabled = false) {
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
  const colorBytes = colorEnabled ? await plater.textureLayerImage(object, slot, true) : null;
  const fastPalette = colorEnabled ? await plater.textureFastPalette(object) : null;
  if (
    request !== heightRequest ||
    useTexturePanel.getState().object !== object ||
    useTexturePanel.getState().activeSlot !== slot
  )
    return;
  const image = parseTextureImage(bytes);
  if (!image) {
    useTexturePanel.setState({ height: null });
    return;
  }
  useTexturePanel.setState({
    height: {
      ...image,
      center: frame.center,
      axis: frame.axis,
      right: frame.right,
      up: frame.up,
      color: colorBytes ? parseTextureImage(colorBytes) : null,
      palette: fastPalette?.entries,
      pureOnly: fastPalette?.pureOnly ?? false,
    },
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
    layerHasColor: Object.fromEntries(state.layers.map((layer, index) => [layer.slot, state.hasColor[index] ?? false])),
    activeSlot,
    loading: false,
  });
  await refreshPictures(object, state.layers, state.imageCrc32);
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
  useTexturePanel.setState({ pictures: {}, pictureUrl: null, layerHasColor: {} });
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

/** Camera world axes brought into the volume's local frame (`capture_view_projection`, GLGizmoTextureDisplacement.cpp:3185-3207). */
export function localViewProjection(
  object: SceneObject,
  right: [number, number, number],
  up: [number, number, number],
): { right: [number, number, number]; up: [number, number, number] } {
  const volume = object.volumes.find((candidate) => candidate.type === "ModelPart");
  const inverse = (m: readonly number[], v: [number, number, number]) => {
    const a = m[0]!;
    const b = m[4]!;
    const c = m[8]!;
    const d = m[1]!;
    const e = m[5]!;
    const f = m[9]!;
    const g = m[2]!;
    const h = m[6]!;
    const i = m[10]!;
    const det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
    if (Math.abs(det) < 1e-12) return v;
    const inv = 1 / det;
    const x = v[0]!;
    const y = v[1]!;
    const z = v[2]!;
    return [
      ((e * i - f * h) * x + (c * h - b * i) * y + (b * f - c * e) * z) * inv,
      ((f * g - d * i) * x + (a * i - c * g) * y + (c * d - a * f) * z) * inv,
      ((d * h - e * g) * x + (b * g - a * h) * y + (a * e - b * d) * z) * inv,
    ] as [number, number, number];
  };
  const normalize = (v: [number, number, number]): [number, number, number] => {
    const len = Math.hypot(v[0], v[1], v[2]);
    return len > 1e-9 ? [v[0] / len, v[1] / len, v[2] / len] : [1, 0, 0];
  };
  const instance = object.instances[0]?.matrix;
  let r = right;
  let u = up;
  if (instance) {
    r = inverse(instance, r);
    u = inverse(instance, u);
  }
  if (volume) {
    r = inverse(volume.matrix, r);
    u = inverse(volume.matrix, u);
  }
  return { right: normalize(r), up: normalize(u) };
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
  const face = brush.paintTool === "face";
  const area = brush.paintTool === "area";
  return plater.paintFacets(
    target.object,
    target.volume,
    "texture",
    {
      triangle: target.triangle,
      hit: target.hit,
      tool: face ? "triangle" : area ? "fill" : brush.tool,
      state: textureErasing(target) ? 0 : 1,
      instance: target.instance,
      camera: area ? undefined : target.camera,
      radius: area || face ? undefined : brush.radius,
      smartFillAngle: brush.angle,
      overhangThresholdDeg: 0,
      upDirection: [0, 0, 1],
      samples:
        area || face
          ? undefined
          : target.samples?.map((sample) => ({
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

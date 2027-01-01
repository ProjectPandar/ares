import type { TextureLayerJson, TextureOptionsJson, TexturePreview } from "@ares-slicer/wasm";
import { create } from "zustand";
import { useApp } from "./store";

export type TextureBrushTool = "circle" | "sphere";

/** The texture-displacement brush: Paint/Erase, Brush with Circle or Sphere, and its radius in mm. */
export const useTextureBrush = create<{
  eraseMode: boolean;
  tool: TextureBrushTool;
  paintTool: "brush" | "face" | "area";
  angle: number;
  radius: number;
  projectOnlyVisible: boolean;
}>(() => ({
  eraseMode: false,
  tool: "circle",
  paintTool: "brush",
  angle: 30,
  radius: 1,
  projectOnlyVisible: false,
}));

export type TextureView = "normal" | "fast";

export interface TextureFastHeight {
  width: number;
  height: number;
  data: Uint8Array;
  center?: [number, number, number];
  axis?: [number, number, number];
  color?: { width: number; height: number; data: Uint8Array } | null;
  palette?: { rgb: [number, number, number]; lab: [number, number, number]; a: number; b: number }[];
  pureOnly?: boolean;
}

interface TexturePanelState {
  object: number | null;
  options: TextureOptionsJson | null;
  layers: TextureLayerJson[];
  activeSlot: number;
  pictureUrl: string | null;
  pictures: Record<number, string>;
  layerHasColor: Record<number, boolean>;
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
}));

let pictureObjectUrls: Record<number, string> = {};
let pictureCrcs: Record<number, number> = {};

export function revokePictures() {
  for (const url of Object.values(pictureObjectUrls)) URL.revokeObjectURL(url);
  pictureObjectUrls = {};
  pictureCrcs = {};
}

/** Loads only the slots whose picture bytes changed; unchanged slots keep their object URL. */
export async function refreshPictures(object: number, layers: TextureLayerJson[], layerCrcs: number[]) {
  const { plater } = useApp.getState();
  if (!plater) {
    revokePictures();
    useTexturePanel.setState({ pictures: {}, pictureUrl: null });
    return;
  }
  const urls: Record<number, string> = {};
  const crcs: Record<number, number> = {};
  for (const [index, layer] of layers.entries()) {
    const crc = layerCrcs[index] ?? 0;
    const kept = pictureCrcs[layer.slot] === crc;
    if (kept) {
      crcs[layer.slot] = crc;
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
    crcs[layer.slot] = crc;
    if (bytes && bytes.length > 0)
      urls[layer.slot] = URL.createObjectURL(new Blob([bytes as BlobPart], { type: "image/png" }));
  }
  for (const [slot, url] of Object.entries(pictureObjectUrls)) {
    if (urls[Number(slot)] !== url) URL.revokeObjectURL(url);
  }
  pictureObjectUrls = urls;
  pictureCrcs = crcs;
  const active = useTexturePanel.getState().activeSlot;
  useTexturePanel.setState({ pictures: urls, pictureUrl: urls[active] ?? null });
}

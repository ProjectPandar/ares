import type { PlatePictures } from "@ares-slicer/wasm";
import type { PlatePictureKind } from "./platePictures";

/** The editable 3D editor viewport that renders export plate pictures. */
export interface PlatePictureRenderer {
  platePictures(kind: PlatePictureKind): Promise<PlatePictures | undefined>;
}

let owner: PlatePictureRenderer | null = null;

/** Registers the editor viewport (`null` clears it while it is disposed). */
export function registerPlatePictures(source: PlatePictureRenderer | null) {
  if (source === null || owner === null || owner === source) owner = source;
}

/** Captures every plate's four raw RGBA views, or `undefined` without WebGL. */
export async function captureExportPlatePictures(kind: PlatePictureKind): Promise<PlatePictures | undefined> {
  const source = owner;
  if (!source) return undefined;
  try {
    return await source.platePictures(kind);
  } catch {
    return undefined;
  }
}

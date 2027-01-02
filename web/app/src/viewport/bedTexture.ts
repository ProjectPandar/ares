import * as THREE from "three";

export type BedTexturePart = {
  texture: THREE.Texture;
  x: number;
  y: number;
  w: number;
  h: number;
};

/** Selected plate logo texture (`PartPlate::render_logo`). */
export type BedTextureAsset =
  { key: string; kind: "logo"; texture: THREE.Texture } | { key: string; kind: "bedtype"; parts: BedTexturePart[] };

/** Decodes a PNG/SVG bed texture (`GLTexture::load_from_file` / `load_from_svg_file`). */
export async function loadBedTexture(bytes: Uint8Array, file: string): Promise<THREE.Texture | null> {
  const lower = file.toLowerCase();
  if (!lower.endsWith(".png") && !lower.endsWith(".svg")) return null;
  const type = lower.endsWith(".svg") ? "image/svg+xml" : "image/png";
  const url = URL.createObjectURL(new Blob([bytes.slice().buffer as ArrayBuffer], { type }));
  try {
    const texture = await new THREE.TextureLoader().loadAsync(url);
    texture.colorSpace = THREE.SRGBColorSpace;
    texture.needsUpdate = true;
    return texture;
  } catch {
    return null;
  } finally {
    URL.revokeObjectURL(url);
  }
}

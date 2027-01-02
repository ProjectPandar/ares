export type TextureImportRepairDecision = "ask" | "none" | "repair";

export type TextureImportResource = readonly [name: string, bytes: Uint8Array];

export interface TextureImportInfo {
  hasImportableTexture: boolean;
}

export interface TextureImportPreviewTexture {
  width: number;
  height: number;
  pixels: Uint8Array;
}

export interface TextureImportPreview {
  positions: Float32Array;
  indices: Uint32Array;
  normals?: Float32Array;
  colors: Uint8Array;
  flatShading: boolean;
  uvs?: Float32Array;
  faceTextureIds?: Int32Array;
  textures?: TextureImportPreviewTexture[];
}

export type TextureImportComputeResult =
  { status: "ready"; clusterColors: [number, number, number][] } | { status: "needsRepair" } | { status: "cancelled" };

export type FilamentKind = "existingPhysical" | "existingMixed" | "newPhysical" | "newMixed";

export interface ExistingFilamentInput {
  hex: string;
  mixed: boolean;
}

export interface TexturedFilamentMatch {
  clusterIndex: number;
  filamentIndex: number | null;
  deltaE: number;
  clusterColor: [number, number, number];
  filamentColor: [number, number, number, number];
}

export interface TexturedMatchState {
  existingCount: number;
  colors: [number, number, number, number][];
  hexes: string[];
  kinds: FilamentKind[];
  displayNumbers: number[];
  matches: TexturedFilamentMatch[];
  dropped: boolean;
}

export interface TexturedImportApplied {
  filamentMatches: TexturedFilamentMatch[];
  addedFilaments: string[];
  extruder: number | null;
}

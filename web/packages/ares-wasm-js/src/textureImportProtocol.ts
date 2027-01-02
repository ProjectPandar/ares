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
  colors: Uint8Array;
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
  preset: string;
  components: number[];
  ratios: number[];
}

export type TextureAutoMixMode = "cmyw" | "rybw";

export type DecomposeMode = "materialList" | "cmyw" | "rybw";

export interface DecomposeComponentState {
  colorHex: string;
  ratio: number;
  filamentIndex: number;
  baseColor: string;
}

export interface DecomposeModeState {
  mode: DecomposeMode;
  matchedColorHex: string;
  matchedRgb: [number, number, number];
  components: DecomposeComponentState[];
  visible: boolean;
  warning: string | null;
  ok: boolean;
}

export interface DecomposeTypeOption {
  label: string;
  filamentType: string;
  group: "project" | "standard";
}

export interface DecomposeDialogState {
  targetColorHex: string;
  targetRgb: [number, number, number];
  preferredType: string;
  options: DecomposeTypeOption[];
  modes: DecomposeModeState[];
  initialMode: DecomposeMode;
  noCardsHint: boolean;
}

export interface TexturedFilamentMatch {
  clusterIndex: number;
  filamentIndex: number | null;
  deltaE: number;
  clusterColor: [number, number, number];
  filamentColor: [number, number, number, number];
}

export interface DialogFilament {
  color: [number, number, number, number];
  hex: string;
  kind: FilamentKind;
  name: string;
  preset: string;
  components: number[];
  ratios: number[];
  number: number;
}

export interface TexturedMatchState {
  existingCount: number;
  filaments: DialogFilament[];
  matches: TexturedFilamentMatch[];
  dropped: boolean;
  autoMixApplied: boolean;
  autoMixMode: TextureAutoMixMode;
}

export interface TexturedImportApplied {
  filamentMatches: TexturedFilamentMatch[];
  addedFilaments: string[];
  extruder: number | null;
}

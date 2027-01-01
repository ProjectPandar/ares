export type TextureImportRepairDecision = "ask" | "none" | "repair";

export type TextureImportResource = readonly [name: string, bytes: Uint8Array];

export interface TextureImportInfo {
  hasImportableTexture: boolean;
  vertices?: [number, number, number][];
  indices?: readonly (readonly [number, number, number])[];
  originalColors?: [number, number, number][];
}

export interface TextureImportPainted {
  vertices: [number, number, number][];
  indices: readonly (readonly [number, number, number])[];
  faceColors: [number, number, number][];
  clusterColors: [number, number, number][];
}

export type TextureImportComputeResult =
  { status: "ready"; painted: TextureImportPainted } | { status: "needsRepair" } | { status: "cancelled" };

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
  matches: TexturedFilamentMatch[];
  dropped: boolean;
}

export interface TexturedImportApplied {
  filamentMatches: TexturedFilamentMatch[];
  addedFilaments: string[];
  extruder: number | null;
}

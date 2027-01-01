/** Texture-displacement project state and bake outcome exchanged with the worker. */
export interface TextureLayerJson {
  slot: number;
  name: string;
  path: string;
  path_in_3mf: string;
  depth_mm: number;
  tiling_scale: number;
  rotation_deg: number;
  offset: [number, number];
  invert: boolean;
  midlevel: number;
  smoothing: number;
  edge_smoothing: boolean;
  edge_smoothing_amount: number;
  auto_connect_islands: boolean;
  tile_enabled: boolean;
  tile_method: number;
  projection_method: number;
  view_project_right: number[];
  view_project_up: number[];
  view_project_projective: boolean;
  view_project_matrix: number[];
  blend_mode: number;
  color_enabled: boolean;
  lscm_seam_angle_deg: number;
  island_padding_mm: number;
  lscm_seam_edges: number[];
  islands: number[][];
  island_groups: number[];
  lscm_uv_overrides: number[][];
}

export interface TextureOptionsJson {
  displace_border: boolean;
  smooth_enabled: boolean;
  smooth_strength: number;
  smooth_iterations: number;
  smooth_skip_border: boolean;
  pipeline_v2: boolean;
  v2_refine_mm: number;
  v2_regularize: boolean;
  v2_max_triangles_k: number;
  v2_relocate: boolean;
  v2_flip_edges: boolean;
  color_mix_enabled: boolean;
  color_despeckle: number;
  color_mix_count: number;
  active_slot: number;
  panel_mode: number;
}

export interface TextureDisplacementState {
  version: number;
  options: TextureOptionsJson;
  layers: TextureLayerJson[];
}

export interface TextureBakeOutcome {
  undoName: string;
  committedParts: number;
  canceled: boolean;
  refined: number;
  budget: number;
  budgetLimited: boolean;
}

export interface TexturePreviewPart {
  volume: number;
  vertices: number[][];
  indices: number[][];
  colors: number[];
}

export interface TexturePreview {
  canceled: boolean;
  palette: [number, number, number][];
  parts: TexturePreviewPart[];
}

export interface TextureLibraryAsset {
  name: string;
  path: string;
  imageData: Uint8Array;
}

/** Texture painting uses the existing paint calls with channel `"texture"` and a layer slot. */
export type PaintToolChannel = import("./types.js").PaintChannel | "texture";

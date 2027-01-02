//! Data carried between the model loader, the painting worker and apply
//! (`TexturePainting.hpp`, `TextureToColor/TextureToColor.hpp`).

use serde::Serialize;

/// Raw encoded texture bytes, or decoded pixel data when width/height are set.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextureImage {
    pub width: i32,
    pub height: i32,
    pub channels: i32,
    pub data: Vec<u8>,
}

/// The textured model handed to the import dialog (`TexturePainting.hpp:23-56`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TexturedMesh {
    pub vertices: Vec<[f32; 3]>,
    pub indices: Vec<[u32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub textures: Vec<TextureImage>,
    pub material_ids: Vec<i32>,
    pub material_texture_map: Vec<i32>,
    pub material_colors: Vec<[f32; 4]>,
    pub uv_coords: Vec<[f32; 2]>,
    pub uv_indices: Vec<[u32; 3]>,
    pub precomputed_face_colors: Vec<[u8; 3]>,
    pub precomputed_vertex_colors: Vec<[f32; 4]>,
}

impl TexturedMesh {
    pub fn has_face_uvs(&self) -> bool {
        !self.uv_indices.is_empty() && !self.uv_coords.is_empty()
    }

    pub fn has_importable_texture(&self) -> bool {
        !self.vertices.is_empty()
            && !self.indices.is_empty()
            && (!self.precomputed_face_colors.is_empty()
                || self.textures.iter().any(|texture| !texture.data.is_empty()))
    }
}

/// The painted mesh returned by the colour worker (`TexturePainting.hpp:58-63`).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaintedMesh {
    pub vertices: Vec<[f32; 3]>,
    pub indices: Vec<[u32; 3]>,
    pub face_colors: Vec<[u8; 3]>,
    pub cluster_colors: Vec<[u8; 3]>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MeshRepairDecision {
    Ask,
    #[default]
    ImportWithoutRepair,
    RepairAndImport,
}

/// `TextureToColorSettings` defaults (`TextureToColor.hpp:27-49`).
#[derive(Clone, Debug, PartialEq)]
pub struct TexturePaintingSettings {
    pub target_colors_num: usize,
    pub smooth_weight: f64,
    pub oversampling_iters: usize,
    pub oversampling_min_face_count: usize,
    pub oversampling_max_face_count: usize,
    pub max_color_distance: f64,
    pub max_cluster_k: usize,
    pub mesh_repair_decision: MeshRepairDecision,
}

impl Default for TexturePaintingSettings {
    fn default() -> Self {
        Self {
            target_colors_num: 4,
            smooth_weight: 0.5,
            oversampling_iters: 0,
            oversampling_min_face_count: 10000,
            oversampling_max_face_count: 1_000_000,
            max_color_distance: 25.0,
            max_cluster_k: 32,
            mesh_repair_decision: MeshRepairDecision::ImportWithoutRepair,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilamentMatch {
    pub cluster_index: usize,
    pub filament_index: Option<usize>,
    pub delta_e: f64,
    pub cluster_color: [u8; 3],
    pub filament_color: [f32; 4],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FilamentKind {
    #[default]
    ExistingPhysical,
    ExistingMixed,
    NewPhysical,
    NewMixed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AutoMixMode {
    #[default]
    Cmyw,
    Rybw,
}

/// An existing project filament as the dialog sees it: RGBA colour, the
/// palette string written by the project and its kind
/// (`TextureImportDialog.cpp:1755-1774`).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExistingFilament {
    pub color: [f32; 4],
    pub hex: String,
    pub kind: FilamentKind,
    pub preset: String,
    pub components: Vec<usize>,
    pub ratios: Vec<i32>,
}

/// One filament of the dialog: the project's own first, then the new ones.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DialogFilament {
    pub color: [f32; 4],
    pub hex: String,
    pub kind: FilamentKind,
    pub name: String,
    pub preset: String,
    pub components: Vec<usize>,
    pub ratios: Vec<i32>,
    pub number: usize,
}

/// The dialog's baseline mapping after `do_auto_match`, virtual compaction and
/// the filament-index row sort (`TextureImportDialog.cpp:2479-2487,3468-3612`).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TexturedMatchState {
    pub existing_count: usize,
    pub filaments: Vec<DialogFilament>,
    pub matches: Vec<FilamentMatch>,
    pub dropped: bool,
    pub auto_mix_applied: bool,
    pub auto_mix_mode: AutoMixMode,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ImageColorscale {
    pub cols: usize,
    pub rows: usize,
    pub bytes_per_pixel: i32,
    pub buf: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TextureComputeOutcome {
    Painted(PaintedMesh),
    NeedsRepair,
}

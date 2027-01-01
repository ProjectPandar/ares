//! Coloured model import (`Model.cpp:357-457`, `TexturePainting.cpp`,
//! `TextureToColor.cpp`): step 2 owns the OBJ vertex-colour route and the
//! precomputed OBJ material colours.

mod aabb;
mod apply;
mod color;
mod generic;
mod glb;
mod load;
mod paint;
mod png;
mod projection;
mod repair;
mod smooth;
mod texture;
mod types;

pub use apply::{
    apply_painted_mesh_to_volume, compact_used_virtual_filaments, do_auto_match, retarget_match,
};
pub use glb::load_glb_textured_mesh;
pub use load::{load_model_texture, load_obj_textured_mesh, load_obj_textured_mesh_with_resources};
pub use paint::face_colors_to_painting;
pub use texture::{decode_texture_rgba, original_face_colors, texture_to_painting};
pub use types::{
    ExistingFilament, FilamentKind, FilamentMatch, MeshRepairDecision, PaintedMesh,
    TextureComputeOutcome, TextureImage, TexturePaintingSettings, TexturedMatchState, TexturedMesh,
};

/// The dialog's compute request (`TexturePainting.cpp:285-429`): pick the
/// precomputed-colour or texture route and report a repair question.
pub fn compute_texture_painting(
    mesh: &TexturedMesh,
    settings: &TexturePaintingSettings,
    cancelled: &dyn Fn() -> bool,
) -> Result<TextureComputeOutcome, crate::SliceError> {
    if mesh.precomputed_face_colors.is_empty() {
        texture::texture_to_painting_with_cancel(mesh, settings, cancelled)
    } else {
        paint::face_colors_to_painting_with_cancel(mesh, settings, cancelled)
    }
}

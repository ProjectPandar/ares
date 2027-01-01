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
mod smooth;
mod texture;
mod types;

pub use apply::{apply_painted_mesh_to_volume, do_auto_match};
pub use glb::load_glb_textured_mesh;
pub use load::{load_obj_textured_mesh, load_obj_textured_mesh_with_resources};
pub use paint::face_colors_to_painting;
pub use texture::texture_to_painting;
pub use types::{
    ExistingFilament, FilamentMatch, MeshRepairDecision, PaintedMesh, TextureImage,
    TexturePaintingSettings, TexturedMatchState, TexturedMesh,
};

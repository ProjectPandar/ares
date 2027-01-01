//! Coloured model import (`Model.cpp:357-457`, `TexturePainting.cpp`,
//! `TextureToColor.cpp`): step 2 owns the OBJ vertex-colour route and the
//! precomputed OBJ material colours.

mod apply;
mod color;
mod load;
mod paint;
mod types;

pub use apply::{
    apply_painted_mesh_to_volume, compute_delta_e, do_auto_match, match_clusters_to_filaments,
};
pub use color::{
    calc_nearest_color_id, calc_rgb_color_difference_by_ciede2000, cluster_adaptive,
    cluster_k_means,
};
pub use load::load_obj_textured_mesh;
pub use paint::{
    adaptive_split_by_vertex_clusters, face_colors_to_painting, quantize_vertex_colors,
};
pub use types::{
    ExistingFilament, FilamentMatch, MeshRepairDecision, PaintedMesh, TextureImage,
    TexturePaintingSettings, TexturedMatchState, TexturedMesh,
};

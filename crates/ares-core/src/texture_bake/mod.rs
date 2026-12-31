//! `libslic3r/TextureBake` primitives (`v2.5.5 3c88cf76`): welding and indexed mesh
//! conversion (`TextureBakeIndex.cpp`, `TextureBakeMesh.cpp`), displacement and the
//! remaining bake stages (`TextureBakeDisplace.cpp`, `TextureBakeSubdivide.cpp`,
//! `TextureBakeRegularize.cpp`, `TextureBakeRelocate.cpp`, `TextureBakeFlip.cpp`,
//! `TextureBakeRepair.cpp`, `TextureBakeDecimate.cpp`, `TextureBakePipeline.cpp`).
//! The oracle is `tools/chain-probe/texture-bake.nix`.

#![allow(
    clippy::excessive_nesting,
    clippy::needless_range_loop,
    reason = "ports of TextureBake C++ loops and stage bodies keep the upstream indexing and nesting"
)]

mod decimate;
mod displace;
mod flip;
mod index;
mod math;
mod mesh;
mod pipeline;
mod regularize;
mod relocate;
mod repair;
mod subdivide;

pub use decimate::{
    DECIMATE_CREASE_COS, DECIMATE_CREASE_WEIGHT, DECIMATE_DEFAULT_HARVEST_TOL, DECIMATE_FLIP_DOT,
    DECIMATE_MAX_VALENCE, DecimateProgressFn, DecimateResult, decimate,
};
pub use displace::{DisplaceBounds, DisplaceSettings, apply_displacement};
pub use flip::{FlipResult, FlipSettings, flip_edges_to_height};
pub use index::{
    TriSoup, WELD_GRID_DECIMATION, WELD_GRID_EXPORT, WELD_GRID_GEOMETRY, WeldResult, weld_vertices,
};
pub use mesh::{IndexedTriangleSet, to_indexed_triangle_set, to_soup};
pub use pipeline::{
    ColorSampleFn, FACE_NO_COLOUR, FACE_UNPAINTED, PipelineMode, PipelineProgressFn,
    PipelineResult, PipelineSettings, clamp_below_bottom, run_pipeline, snap_bottom_to_flat,
};
pub use regularize::{RegularizeOptions, RegularizeRejectStats, RegularizeResult, regularize_mesh};
pub use relocate::{RelocateResult, RelocateSettings, relocate_to_contours};
pub use repair::{
    EdgeDefects, RepairOptions, count_area_slivers, count_edge_defects, resolve_t_junctions,
};
pub use subdivide::{
    IndexedMesh, SUBDIVIDE_GRADE, SUBDIVIDE_MAX_ITERATIONS, SUBDIVIDE_SAFETY_CAP,
    SUBDIVIDE_SHARP_ANGLE_DEG, SubdivideProgressFn, SubdivideResult, SubdivideWithinFn, VertStore,
    subdivide, to_indexed, to_indexed_fast, to_non_indexed,
};

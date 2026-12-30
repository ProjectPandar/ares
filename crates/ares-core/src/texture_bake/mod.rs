//! `libslic3r/TextureBake` slice 1: position welding, indexed mesh ↔ soup conversion,
//! and smooth-normal displacement (`TextureBakeIndex.cpp`, `TextureBakeMesh.cpp`,
//! `TextureBakeDisplace.cpp`; v2.5.5 `3c88cf76`). The oracle is
//! `tools/chain-probe/texture-bake.nix`.

mod displace;
mod index;
mod math;
mod mesh;

pub use displace::{DisplaceBounds, DisplaceSettings, apply_displacement};
pub use index::{
    TriSoup, WELD_GRID_DECIMATION, WELD_GRID_EXPORT, WELD_GRID_GEOMETRY, WeldResult, weld_vertices,
};
pub use mesh::{IndexedTriangleSet, to_indexed_triangle_set, to_soup};

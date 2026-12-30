# Loaded Mesh Volume Before Centering

## Upstream Source Boundary

- `libslic3r/TriangleMesh.cpp:61-70` (`fill_initial_stats`): `its_volume` computes the mesh volume when the `TriangleMesh` is constructed from its vertices and triangles.
- `libslic3r/TriangleMesh.cpp:1479-1495` (`its_volume`): the float sum over triangles in the imported mesh coordinate system.
- `libslic3r/TriangleMesh.cpp:246-251` (`volume()`): returns the cached `m_stats.volume`; `TriangleMesh.cpp:287-295` (`translate`) moves vertices without recomputing it.
- `libslic3r/Model.cpp:2793-2808` (`ModelVolume::center_geometry_after_creation`): translates the mesh by `-(float)shift` after construction; the cached volume stays the pre-centering value.
- `libslic3r/Model.cpp:2564-2603` (`ModelObject::print_info`): prints `raw_mesh().volume()` after applying volume transforms (`Model.cpp:1690-1701`), whose determinant scales the cached value (`TriangleMesh.cpp:353-363`).
- `Format/AMF.cpp:644-677`: builds the mesh from compactified/flipped vertices and centers it afterwards.
- `Format/bbs_3mf.cpp:3989-3991,5865-5867,5326-5347,5560-5572`: unit-scaled vertices are placed into `TriangleMesh` before `ModelObject::add_volume` centers it.
- `Format/STEP.cpp:672-679` and `TriangleMesh.cpp:197-225` (`from_stl`): tessellated facets become a `TriangleMesh` with cached volume before `add_volume` centers it.

## Rust Destination Boundary

- `crates/ares-core/src/project/domain/multipart.rs`: `stl_volume` and `stl_oltp_volume` store `LoadedStl.volume` on the centered `ProjectVolume`; `crates/ares-core/src/project/domain/stl_units.rs::from_model` does the same for the orientation/export model.
- `crates/ares-core/src/project/amf/context.rs::finish_volume`: cache `its_volume` of the compactified, winding-flipped vertices before `indexed_model_part_named` centers them.
- `crates/ares-core/src/project/load/mesh_prepare.rs::prepare`: cache the unit-scaled raw mesh volume after winding normalization and before centering.
- `crates/ares-core/src/cad/mesh_build.rs::build_volumes`: cache the raw tessellated mesh volume (f32 vertices, matching Native's `Vec3f` conversion) before centering.
- `crates/ares-core/src/project/domain/repair.rs::repair_mesh`: keep resetting `stats_volume` only when repair actually replaces the geometry, so an unmodified volume retains the loaded value and a modified volume recomputes statistics from the repaired centered mesh as Native's replacement `TriangleMesh` does.

## Included Behavior

- `--info` and `--repair --info` print the same volume as Native for STL meshes whose raw and centered float sums differ in the last digit, including the `--repair` case where repair makes no change.
- AMF, plain/saved 3MF and STEP `--info` volumes use the same pre-centering value as Native.

## Deferred Adjacent Behavior

- Volume transformations, unit conversion scaling (`scale_stats_volume`) and transformed `raw_mesh()` determinant scaling keep their existing arithmetic.

## Shared 3MF meshes

- `libslic3r/Format/bbs_3mf.cpp:5274-5361,5560-5572`: `add_volume_with_shared_mesh`
  copies the owner volume's shared `TriangleMesh` pointer, so shared volumes inherit
  the owner's cached `m_stats.volume`; `print_info` still scales it by each volume's
  own transform determinant.
- `crates/ares-core/src/project/domain/shared_mesh.rs::materialize_meshes` stores the
  owner's cached `stats_volume` with the shared geometry and copies it onto every
  matched shared volume instead of keeping each loaded mesh's independent pre-centering
  value.
- `--info --repair` on a 3MF whose `mesh_shared` parts reference a different source mesh
  prints the owner volume's cached volume for each shared part, matching Native.

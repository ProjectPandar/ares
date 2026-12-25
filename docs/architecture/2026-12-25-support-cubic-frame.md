# Support cubic octree uses the centered object frame

## Upstream boundary

- `OrcaSlicer/src/libslic3r/PrintObject.cpp:1169-1256`
  (`PrintObject::prepare_adaptive_infill_data`): for both `ipAdaptiveCubic`
  and `ipSupportCubic`, transforms the object mesh once into the centered
  `PrintObject` frame with `to_octree * object_trafo` where `object_trafo`
  starts from `this->trafo_sliced()` (`Print.hpp:327-328`, `PrintObject.cpp:91-110`).
  Mesh vertices are stored in `indexed_triangle_set` (`Vec3f`), while internal
  bridge surfaces collected at `PrintObject.cpp:3357-3364` (`surfaces_w_layer`)
  are triangulated in the same centered frame (`PrintObject.cpp:1203-1208`)
  and rotated into octree coordinates as `Vec3d`.
- `OrcaSlicer/src/libslic3r/Fill/FillAdaptive.cpp:1472-1531`
  (`transform_center`, `build_octree`): rotates octree cube centers back to
  the centered `PrintObject` frame with pure rotation and no extra XY
  translation.

## Overhang frame and prior comment

In Ares, `raw_intersections::slice_projected_objects`
(`crates/ares-core/src/project_slice/raw_intersections.rs:99-133`) slices all
volumes in the centered `PrintObject` frame via `centering::center`. All layer
`fill_surfaces` in `PreparedSurfaceTypeObject` (`horizontal.records`) and the
internal-bridge candidates collected by `prepare_infill::bridge_over_infill`
therefore enter `adaptive/preparation.rs::prepare_support` already in that
centered frame. `triangulate_expolygon_3d` unscales those centered polygons to
millimeters (`f64`) at `bottom_z` before passing them to `build_object_octree`.

The comment in `fill_entities/adaptive.rs` stating that surface coordinates
include the XY object translation was a leftover from before slicing moved
into the centered `PrintObject` frame; the earlier adaptive-frame change
(`docs/architecture/2026-10-15-adaptive-modifier-object-frame-addendum.md`)
switched `OctreeKind::Adaptive` to `centered_transform` with zero offset while
keeping `OctreeKind::Support` isolated on the uncentered `group.transform`
path. As a result, whenever an object's raw XY bounding-box center was
nonzero, `OctreeKind::Support` subtracted that center from already-centered
overhang triangles and added it back to the returned cube centers, misaligning
the octree from both overhangs and centered fill surfaces.

## Rust boundary

- `crates/ares-core/src/project_slice/fill_entities/adaptive.rs`:
  `octree_for`, `build_object_octree`, and `build_in_frame` use
  `centered_transform` (`centering::center`) for both `OctreeKind::Adaptive`
  and `OctreeKind::Support`, narrow rotated mesh vertices to `f32` (`Vec3f`)
  for both kinds, rotate the `f64` overhang payload directly without
  subtracting an offset, and remove the per-kind frame branches.
- `crates/ares-core/src/project_slice/fill_entities/adaptive/preparation.rs`:
  propagate `Result<(), SliceError>` from `prepare_support` so
  `build_object_octree` can call `centered_transform`.
- `crates/ares-core/src/fill/adaptive/octree.rs` and
  `crates/ares-core/src/project_slice/fill_entities/adaptive/body_trees.rs`:
  drop the unused `world_offset` translation parameter and redundant
  `build_adaptive_octree` wrapper so `build_octree` matches upstream
  `FillAdaptive::build_octree`.

## Included and deferred

- Included: unified centered object frame for single-body `AdaptiveCubic` and
  `SupportCubic` octree construction, `Vec3f` mesh vertex narrowing for both
  kinds, `f64` overhang triangle rotation without offset shift, removal of the
  redundant `world_offset` translation and stale comment.
- Deferred: belt-printer `BeltSlice.centered_transform` and
  `m_belt_global_z_offset` (`PrintObject.cpp:1194-1196`) inside `adaptive.rs`
  and `body_trees.rs`.

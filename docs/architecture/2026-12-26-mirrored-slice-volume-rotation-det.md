# Mirrored Volume `slice_volume` Rotation Determinant Guard

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/PrintObjectSlice.cpp:118-124` (`slice_volume`):
  ```cpp
  MeshSlicingParamsEx params2 { params };
  params2.trafo = params2.trafo * volume.get_matrix();
  if (params2.trafo.rotation().determinant() < 0.)
      its_flip_triangles(its);
  layers = slice_mesh_ex(its, zs, params2, throw_on_cancel_callback);
  ```
- `OrcaSlicer/src/libslic3r/GCode/SeamPlacer.cpp:2138-2140` (`SeamPlacer::init`) and `PrintObjectSlice.cpp:1798-1810` (`PrintObject::slice_single_volume_regions`): slice precise-seam modifier volumes through the same `slice_volume` guard.
- `Eigen/src/Geometry/Transform.h:1052-1068` (`Transform::rotation()` -> `computeRotationScaling`): extracts `rotation = U' V^T` by negating the last column of `U` whenever `det(U V^T) < 0`, so `rotation().determinant()` is `+1.0` for every non-singular transform (including reflections where `linear().determinant() < 0`). Closed meshes still produce identical `ExPolygon` contours under `FillRule::NonZero`, while open/non-manifold meshes retain the unflipped triangle edge traversal order during `chain_lines_by_triangle_connectivity` and `chain_open_polylines_close_gaps`.

## Rust Destination Boundary

- `crates/ares-core/src/project/transform.rs` (`Transform3d::rotation_determinant`): compute the determinant of the rotation factor returned by `crate::geometry::rotation_scaling::compute_rotation_scaling`.
- `crates/ares-core/src/project_slice/raw_intersections.rs` (`slice_projected_objects`): replace `slicing_transform.linear_determinant() < 0.0` with `plane_transform.rotation_determinant() < 0.0` to match `params2.trafo.rotation().determinant() < 0.`.
- `crates/ares-core/src/project_slice/seam_placement/precise_seam/cache.rs` (`slice_volume_layers`): apply the matching `plane_transform.rotation_determinant() < 0.0` guard for precise-seam volume slicing.

## Included

- Exact `params2.trafo.rotation().determinant() < 0.` semantics for `slice_volume` and `slice_single_volume_regions` using the existing `geometry::rotation_scaling` Eigen `computeRotationScaling` port.
- Leaving watertight mirrored meshes and un-mirrored meshes unchanged while matching upstream loop-repair chaining on mirrored open/non-manifold meshes.

## Deferred

- `GLGizmoBrimEars.cpp:1002` (GUI-only gizmo, outside `libslic3r`).
- `SeamPlacer.cpp:1003,1027` (`its_transform(..., true)`), `PrintObject.cpp:5313`, and `TriangleMeshSlicer.cpp:2254`, which explicitly test the full 3x3 linear determinant rather than `rotation()`.

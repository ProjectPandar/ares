# Seam BVH triangle centroid multiplication

## OrcaSlicer boundary

- `src/libslic3r/AABBTreeIndirect.hpp:677-722`,
  `build_aabb_tree_over_indexed_triangle_set`: builds the 3D AABB tree used
  by `SeamPlacer.cpp:213-217` (`raycast_visibility`). Each triangle's split
  centroid is computed at `:710` as:
  `n.m_centroid = (1./3.) * (v1 + v2 + v3);`
  In Eigen `Vector3f`, the scalar multiplication evaluates as
  `(v1 + v2 + v3) * float(1.0 / 3.0)` (multiplication by the single-precision
  reciprocal `0x3eaaaaab`), not division by `3.0f`.
- `src/libslic3r/AABBTreeIndirect.hpp:129-215`, `build_recursive` and
  `partition_input`: partitions triangles on the longest bounding-box axis
  using median-of-three quickselect on `centroid()(dimension)`.
- `src/libslic3r/AABBTreeIndirect.hpp:401-443`,
  `intersect_ray_recursive_first_hit`: visits the left child before the right
  child and updates the hit only on strict `<` (`right_hit.t < min_t`). On an
  exact distance tie between two coplanar opposite-facing triangles (such as
  degenerate collapsed pairs produced by `its_short_edge_collpase`), the
  earlier leaf in the AABB tree determines whether `face_normal.dot(ray_dir)
  <= 0` (`SeamPlacer.cpp:215`) counts the ray as occluded or visible.

When two coplanar opposite-facing triangles sum their shared coordinates in
different orders (`(a + b) + c` vs `(a + c) + b`), the two sums can differ by
1 ULP in `f32`. Multiplying by `1.0f / 3.0f` rounds both sums to the same
centroid value so the original index order is preserved, whereas dividing by
`3.0f` can round them to adjacent floats and swap their partition order,
flipping ray occlusion on every ray hitting the pair.

## Rust boundary

- `crates/ares-core/src/project_slice/seam_placement/mesh.rs`,
  `Triangle::centroid`: previously returned
  `(self.vertices[0] + self.vertices[1] + self.vertices[2]) / 3.0`. It now
  computes `(self.vertices[0] + self.vertices[1] + self.vertices[2]) *
  (1.0_f32 / 3.0)`, matching `AABBTreeIndirect.hpp:710` and the existing
  `contour_z/tree.rs` AABB tree builder.

## Included and deferred

Included: the centroid formula in `seam_placement/mesh.rs::Triangle::centroid`
used by `seam_placement/spatial/bvh/build.rs::assign_median_ranks` and
`build_sah`.
Deferred: nothing of `build_aabb_tree_over_indexed_triangle_set`.

Verification: `sweep_parity/large_models/seam_bvh_centroid.rs` compares the
complete output for a 66-triangle, 1 mm-tall cylinder paired with two
coplanar opposite-facing triangles at X coordinates `(0.60, 1.55, 3.87)` on the
Prusa MK4 with `seam_position=aligned`. Under `/ 3.0` the occluded face sorts
ahead of the visible face and shifts the aligned seam; under `* (1.0 / 3.0)`
their centroids tie and the seam matches Native.

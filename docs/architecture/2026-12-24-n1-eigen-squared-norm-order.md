# N1: Eigen squaredNorm reduction order in the seam mesh

## OrcaSlicer boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/GCode/SeamPlacer.cpp:1018-1019` decimates the occlusion and
  negative-volume meshes before seam sampling.
- `src/libslic3r/ShortEdgeCollapse.cpp:99` grows `edge_len` with
  `edge_len * (1.0f + 1.0 - decimation_ratio)`; the unsuffixed `1.0` makes the
  whole factor and product double before narrowing to float.
- `src/libslic3r/ShortEdgeCollapse.cpp:117` compares
  `(vertex_keep - vertex_remove).squaredNorm()` with the float squared limit.
  `ShortEdgeCollapse.cpp:55-57` keeps ordinary `Vec3f::dot` products.

Eigen's `MatrixBase::squaredNorm()` (`Eigen/src/Core/Dot.h:23-25`) reduces
`a.unaryExpr(squared_norm_functor()).sum()` through `redux_novec_unroller`
(`Eigen/src/Core/Redux.h:104-106`), which halves a fixed length of three into
one element plus the remaining two: `x*x + (y*y + z*z)`. `MatrixBase::dot()`
(`Eigen/src/Core/Dot.h:52-54`) uses `dot_impl` -> `inner_product_impl`
(`Eigen/src/Core/InnerProduct.h:120-123`) with `(a*b) + accum`
(`:204-210`), staying left to right: `(x*x + y*y) + z*z`. For `Vec3f` the
SSE2 packet width (4) exceeds the vector length, so the scalar reduction path
applies; for `Vec3d` the packet path stays left to right as well.

Included: `squaredNorm()` and `normalized()` on the seam mesh `Vec3`, the
short-edge collapse edge length test, and the double-valued `edge_len`
growth. Deferred: `Vec3::dot` itself (kept left to right) and unrelated mesh
predicates.

## Rust boundary and audit of other 3D norms

- `crates/ares-core/src/project_slice/seam_placement/mesh.rs:29-40`
  `Vec3::norm_squared` delegates to `dot(self)` and `normalized` recomputes
  `dot(self)`. Use `x*x + (y*y + z*z)` for `norm_squared`; make `norm` and
  `normalized` use it, keeping `dot` left to right.
- `crates/ares-core/src/project_slice/seam_placement/short_edge_collapse/mod.rs:169`
  uses `distance.dot(distance)`; switch to `distance.norm_squared()`.
- `.../short_edge_collapse/mod.rs:37` computes the growth in `f32`; evaluate
  `f64::from(edge_len) * (2.0 - f64::from(decimation_ratio))` and narrow.
- Other 3D norm ports checked: `geometry/mesh_normals.rs`,
  `project_slice/profile/adaptive.rs`, `project/export_stl/helpers.rs`,
  `support_material/tree/organic/branch_mesh/vector.rs` (`f32` paths),
  `plater/eigen.rs`, `project/export_stl/repair/cdt2.rs`,
  `fill/adaptive/octree/frame.rs`, `mesh_slicer/coplanar.rs`,
  `project_slice/contour_z`, `gcode_thumbnails/render/mesh.rs` and
  `motion/scarf/split.rs` already use the matching `f32`/`f64` order.
  `project/facets_annotation/selector.rs:36` also used left-to-right order
  for an `f32` `normalized()` and produced NaN for zero vectors; a follow-up
  commit fixes it to `x*x + (y*y + z*z)` with zero vectors returned unchanged,
  matching Eigen `Vec3f::normalized()` (`Core/Dot.h:91-102`) for
  `its_face_normal` (`TriangleMesh.hpp:349-352`), the cursor direction
  (`TriangleSelector.cpp:2119`), `ParametrizedLine::Through`
  (`Geometry/ParametrizedLine.h:63-65`) and its squared distance (`:81-90`).
  `project_slice/gcode_emit/processor/moves/actual_speed.rs:173` already uses
  `x*x + (y*y + z*z)`.

## Verification

New Native-backed parity cases in
`crates/ares-cli/tests/orca_parity/sweep_parity/n1_seam_mesh.rs` slice the
bundled `OrcaCube_v2.drc` with stock K1 and Neptune 3 Max 1.0 profiles in
both lanes and compare complete G-code and reports against Native. Both cases
fail before this change with different seam travel.

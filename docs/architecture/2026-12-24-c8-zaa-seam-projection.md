# C8: ZAA seam projection uses the 3D loop segment

## OrcaSlicer boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/ExtrusionEntity.cpp:235-253`
  `ExtrusionLoop::get_closest_path_and_point` calls
  `foot_pt(path.polyline.points, Point3(point))`, so the target is a 3D point
  `(seam.x, seam.y, 0)` and each segment is projected by the 3D overload.
- `src/libslic3r/Polyline.cpp:624-645` `foot_pt(const Points3&, const Point3&)`
  projects onto each 3D `Line3` and selects the segment by the 3D
  `(foot - target).squaredNorm()`; the returned foot's x/y are then used for
  the across-path 2D distance in `get_closest_path_and_point`.
- `src/libslic3r/Point.cpp:336-350` `Point3::projection_onto(Line3)` projects in
  2D with `Point::projection_onto(Line)`, then interpolates Z using
  `t = clamp(distance2d(proj, a) / line.length_3d, 0, 1)` and truncates the
  resulting `z`; degenerate 3D lines return `a.z()` with the 2D projection.

Included: 3D `foot_pt` projection and squared-distance selection for seam
closest-path queries and split projection. Deferred: seam placement/cost
changes, unchanged.

## Rust boundary

- `crates/ares-core/src/project_slice/seam_placement/split.rs:57-131`
  `closest_projection` projects only XY and compares 2D squared distances, so
  non-planar ZAA loop segments choose a different foot point and split index.
- Implement the 3D segment projection matching `Point3::projection_onto(Line3)`,
  compare per-path segments by 3D squared distance to `(target.x, target.y, 0)`
  while comparing candidate paths by 2D distance, and keep the chosen foot's
  x/y in `Projection`.

## Verification

New Native-backed parity case in
`crates/ares-cli/tests/orca_parity/sweep_parity/c8_zaa_seam.rs` slices
`OrcaSlicer/tests/data/frog_legs.obj` with the stock Elegoo Centauri Carbon
0.4 nozzle profile and `zaa_enabled=1`, `seam_position=aligned` in both lanes
and compares complete G-code and reports against Native. The contour mesh also
applies the same double-precision volume and instance vertex transforms as
`ModelObject::raw_mesh` and `PrintObject::contour_z` before casting to float,
so the 3D projection sees Native mesh Z values. Before this change projected
seam points and split Z/E values differ from Native.

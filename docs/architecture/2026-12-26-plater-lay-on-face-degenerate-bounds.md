# Lay-on-Face Degenerate Hull and Normal Selection Bounds

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/LayOnFace.cpp:113-156` (`lay_on_face_planes`): discards degenerate coplanar hull facets with zero width/height or area below `5.0`, and sorts surviving candidate planes by descending area.
- `OrcaSlicer/src/libslic3r/LayOnFace.cpp:159-182` (`find_largest_plane`, `find_plane_by_normal`): `find_plane_by_normal` returns `-1` (no match) when the direction normalizes to non-finite values (e.g. `[0, 0, 0]` or `NaN`), and `find_largest_plane` compares finite downward projections without trapping.

## Destination Boundary

- `crates/ares-core/src/plater/lay_on_face.rs`: guard `plane_outline`, `convex_hull_2d`, and `polygon_area` against collinear/zero-width facets (`!(width > 0 && height > 0)`), discard non-finite areas via `!(area >= 5.)`, and sort planes with `f32::total_cmp`.
- `crates/ares-core/src/plater/lay_on_face/ground.rs`: return `None` (`GroundFaceOutcome::PointMiss`) in `select_plane` for zero or non-finite `GroundFace::Normal` inputs, and replace `.partial_cmp(...).unwrap()` with `f64::total_cmp` in `GroundFace::Largest` and `GroundFace::Normal`.

## Included vs Deferred

- Included: panic-free `lay_on_face_planes` on degenerate/singular inputs and panic-free `select_plane` for zero/non-finite normals.
- Deferred: none.

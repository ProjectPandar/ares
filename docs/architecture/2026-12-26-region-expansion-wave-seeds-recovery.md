# `RegionExpansion::wave_seeds` Vertex-Coincident Endpoint Recovery (`RegionExpansion.cpp:267-354`)

## Upstream Boundary
- `OrcaSlicer/src/libslic3r/Algorithm/RegionExpansion.cpp:267-354` (`Algorithm::wave_seeds`):
  - Lines `267-274` contain a legacy `assert(...)` assuming that every open seed segment has at least one newly created intersection endpoint (`front.z() < 0 || back.z() < 0`), immediately followed by a comment and two recovery branches (`:275-322`) that handle both:
    - open segments whose endpoints coincide with existing polygon vertices (`front != back && front.z() >= 0 && back.z() >= 0`), recovering `src_id` and `boundary_id` by scanning path points and falling back to AABB sampling; and
    - closed segments whose repeated front/back vertex carries a boundary index (`front == back && front.z() < idx_boundary_end`), scanning path points for a source vertex.
  - Lines `331`, `337`, `345`, and `351` likewise place `assert(...)` ahead of runtime `if` guards (`intersection_point_valid(is)` and `boundary_id >= 0`).
  - Release builds of OrcaSlicer compile with `-DNDEBUG`, stripping all `assert(...)` checks so the recovery branches execute normally.

## Rust Destination Boundary
- `crates/ares-core/src/geometry/region_expansion/wave_seeds.rs` (`recover_path` / `recover_path_after_topology`):
  - Remove `assert_source_topology` and the redundant `debug_assert!` checks guarding paths that already have explicit recovery branches, so debug and test builds (where Rust keeps `debug_assert!` enabled) execute the same recovery logic as release OrcaSlicer instead of panicking.

## Included
- Remove `assert_source_topology` (`RegionExpansion.cpp:267-274`).
- Remove the `debug_assert!` checks directly preceding `if valid(candidate)` and `if let Some(boundary) = boundary` (`RegionExpansion.cpp:331,337,345,351`), and guard the closed-contour fallback on `(boundary_end..src_end).contains(&front.z)`.

## Deferred
- No algorithmic change to `wave_seeds` clipping, split merging, or wave propagation; release-mode geometry output is unchanged.

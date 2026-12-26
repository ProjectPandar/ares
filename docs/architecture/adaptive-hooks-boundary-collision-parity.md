# Adaptive infill hook pair-connect boundary collision parity

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/Fill/FillAdaptive.cpp:832` (`connect_lines_using_hooks` collinear merge): removes collinear-merged source segments from `rtree` (`rtree.remove(closest.front())`).
- `src/libslic3r/Fill/FillAdaptive.cpp:1022-1035` (`connect_lines_using_hooks` boundary insertion): appends all `boundary.contour` and `boundary.holes` edges to `rtree` in `mk_rtree_seg` float coordinates with `poly_idx >= lines_src.size()`.
- `src/libslic3r/Fill/FillAdaptive.cpp:1145-1152` (`connect_lines_using_hooks` `could_connect` check): queries `rtree` with `bgi::intersects(mk_rtree_seg(first_i_point, nearest_i_point))` excluding only `first_i.intersect_line` and `nearest_i.intersect_line`, rejecting any pair-connect anchor line that intersects another infill line or any boundary contour/hole edge.

## Ares destination boundary

- `crates/ares-core/src/fill/adaptive/hooks/touching.rs`:
  - Return the live (non-collinear-removed) mask from `collect` alongside `touching` pairs so removed collinear segments are excluded from the collision index.
- `crates/ares-core/src/fill/adaptive/hooks/hook.rs`:
  - Build `(segments, segment_ids)` in `collision_segments` excluding collinear-removed source slots (preventing synthetic `(0, 0)-(0, 0)` entries in `LineDistanceTree`) and expose `has_collision_excluding` over `params.index`.
- `crates/ares-core/src/fill/adaptive/hooks/pair.rs`:
  - Replace the `source`-only crossing scan in `connect_pair` with `params.has_collision_excluding(first_pt, nearest_pt, first.intersect_line, nearest.intersect_line)` so pair-connections crossing cavity holes or concave contours fall back to `add_hook`.
- `crates/ares-core/src/fill/adaptive/hooks.rs`:
  - Thread `live` and `segment_ids` into `HookParams`.

## Included and deferred behavior

- Included: `could_connect` boundary contour and hole collision checks via `params.index`, and excluding collinear-merged segments from the collision `LineDistanceTree`.
- Deferred: unconditional `connect_lines_using_hooks` entry when `hook_length <= 0.0` (`FillAdaptive.cpp:649, 801, 1933-1935`) and `has_tjoint` parity (`FillAdaptive.cpp:899-925`) are handled in the following slice.

## Verification

Add CLI parity tests in `crates/ares-cli/tests/orca_parity/sweep_parity/adaptive_hooks_boundary_collision.rs` slicing the inline dome-with-internal-cavities STL under `supportcubic` (`60%` density at `0.20 mm` layer height, and `30%` density with `infill_combination = 1`). Verify RED before the fix and GREEN after the fix in both `official` and `seeded` Native 2.5.0 lanes.

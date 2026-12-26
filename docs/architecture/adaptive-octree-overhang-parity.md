# Single-body adaptive cubic octree overhang parity

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/PrintObject.cpp:1169-1257` (`PrintObject::prepare_adaptive_infill_data`):
  - Collects every active `(line_spacing, is_support_cubic)` set across printing regions (`:1178-1188`).
  - Triangulates all original internal-bridge candidate surfaces (`surfaces_w_layer`) at `float(layer->bottom_z())` and rotates them into the octree frame (`:1199-1211`).
  - Passes `overhangs.front()` into `FillAdaptive::build_octree(...)` for **every** spacing set on a single-body object (`:1255`) — both `ipAdaptiveCubic` (`support_overhangs_only = false`) and `ipSupportCubic` (`support_overhangs_only = true`).

## Ares destination boundary

- `crates/ares-core/src/project_slice/fill_entities/adaptive/preparation.rs`:
  - Generalize `prepare_support` to `prepare_single_body` so single-body objects prepare octrees for every active `(spacing, is_support)` pair from `spacing.active_sets()` with the triangulated internal-bridge `overhang_triangles`, matching the multi-body path in `body_trees.rs:123-128`.
- `crates/ares-core/src/project_slice/fill_entities/adaptive.rs`:
  - Remove the lazy `&[]` single-body `OctreeKind::Adaptive` fallback in `octree_for` so both `OctreeKind::Adaptive` and `OctreeKind::Support` read the prepared octree populated by `prepare_octrees`.

## Included and deferred behavior

- Included: single-body `AdaptiveCubic` octree construction receiving triangulated internal-bridge overhangs in `prepare_octrees`.
- Deferred: `connect_lines_using_hooks` boundary/hole collision and `hook_length < SCALED_EPSILON` gating (`FillAdaptive.cpp:649, 801, 1022-1035, 1145-1152`) are tracked in separate slices.

## Verification

Add CLI parity tests in `crates/ares-cli/tests/orca_parity/sweep_parity/adaptive_octree_overhangs.rs` slicing an inline dome-with-internal-cavities STL under `adaptivecubic` (`45%` density, `0.28 mm` and `0.24 mm` layer heights, plus `enable_arc_fitting = 0`). Verify RED before the fix and GREEN after the fix in both `official` and `seeded` Native 2.5.0 lanes.

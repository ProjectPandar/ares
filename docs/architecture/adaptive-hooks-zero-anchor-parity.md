# Adaptive infill hook zero-anchor gating and T-joint lookup parity

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/Fill/FillAdaptive.cpp:1933-1935, 801` (`Filler::_fill_surface_single` / `connect_lines_using_hooks`): invokes `connect_lines_using_hooks` unconditionally whenever `all_polylines.size() > 1`, even when `infill_anchor = 0` (`hook_length == 0.0`). Collinear segment merging (`:815-855`), short T-joint line dropping/trimming (`:887-1008`), touching-endpoint midpoint merging (`:1045-1075`), and pair-connections within `hook_length_max` (`:1120-1240`) all still run.
- `src/libslic3r/Fill/FillAdaptive.cpp:649` (`add_hook`): gates only open hook creation with `if (hook_length < SCALED_EPSILON) return;`.
- `src/libslic3r/Fill/FillAdaptive.cpp:899-925` (`has_tjoint`):
  - Projects endpoints onto non-collinear-removed `lines_src` lines with `t > SCALED_EPSILON && t < l2 - SCALED_EPSILON`.
  - Finds the single nearest matching `rtree` segment in `mk_rtree_point`/`mk_rtree_seg` float coordinates (including lines dropped earlier in the T-joint loop).
  - Returns `std::nullopt` if that nearest polyline was dropped (`pl.points.empty()`), and otherwise verifies `Line{ pl.front(), pl.back() }.distance_to_squared(pt) <= 1000 * 1000` against the current polyline endpoints.

## Ares destination boundary

- `crates/ares-core/src/fill/adaptive/hooks.rs`:
  - Remove `|| hook_length <= 0.0` from the early-return guard in `connect_lines_using_hooks` so only `lines.len() <= 1` returns early.
  - Align `nearest_tjoint` with `has_tjoint` (`FillAdaptive.cpp:899-925`): query all `live_in_rtree` source lines with `scaled_epsilon` interior projection bounds in float-truncated coordinates, stop with `None` if the nearest match was dropped, and validate the 1000-unit radius against the current `working[other]` endpoints.
- `crates/ares-core/src/fill/adaptive/hooks/hook.rs`:
  - Add `if params.length < params.epsilon { return; }` at the start of `add_hook` (`FillAdaptive.cpp:649`).
- `crates/ares-core/src/fill/adaptive/hooks/geometry.rs`:
  - Pass `scaled_epsilon` into `projects_interior` (`t > scaled_epsilon && t < l2 - scaled_epsilon`).

## Included and deferred behavior

- Included: `infill_anchor = 0` hook-pipeline execution with `add_hook` `hook_length < SCALED_EPSILON` gating, and `has_tjoint` parity.
- Deferred: no changes to `FillAdaptive::Filler::fill_surface` multiline routing (`params.multiline > 1`) or downstream `connect_infill`.

## Verification

Add CLI parity tests in `crates/ares-cli/tests/orca_parity/sweep_parity/adaptive_hooks_zero_anchor.rs` slicing the inline dome-with-internal-cavities STL with `infill_anchor = 0` (`infill_anchor_max = 0` and `12`) across both `adaptivecubic` and `supportcubic`. Verify RED before the fix and GREEN after the fix in both `official` and `seeded` Native 2.5.0 lanes.

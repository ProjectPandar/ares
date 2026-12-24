# C3: lockedzag honors `symmetric_infill_y_axis`

## OrcaSlicer boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/Fill/Fill.cpp:1463-1474` assigns
  `params.symmetric_infill_y_axis = surface_fill.params.symmetric_infill_y_axis`
  for `ipCrossZag` and `ipLockedZag` (and `ipZigZag`).
- In the per-expolygon fill loop (`Fill.cpp:1496-1499`), when that flag is set,
  it records `params.symmetric_y_axis = extended_object_bounding_box().center().x()`
  and mirrors the outer `expoly` with `symmetric_y`.
- `FillLockedZag::fill_surface_locked_zag` (`FillRectilinear.cpp:3968-4036`)
  reuses the incoming `FillParams` for both skeleton and skin `fill_surface`
  calls (the skin pass only clears `locked_zag`), so both sub-fills keep the
  symmetric flag and mirror their produced lines back at
  `FillRectilinear.cpp:2911-2913`. The lock-region maps stay in the original
  coordinates.
- `FillRectilinear.cpp:3490-3496` routes lockedzag through
  `fill_surface_by_lines`, which owns that mirror-back step.

Included: symmetric mirroring of the lockedzag outer expolygon, mirror-back of
both inner skeleton/skin line sets about the extended object bbox center.
Deferred: other patterns and non-lockedzag grid logic, unchanged.

## Rust boundary

- `crates/ares-core/src/project_slice/fill_entities/locked_zag.rs:60-82`
  passes the original expolygon to `fill_surface_locked_zag` and returns the
  inner `fill_rectilinear_surface` polylines without mirroring, ignoring
  `params.symmetric_infill_y_axis`.
- Mirror the expolygon about the `extended_object_bounding_box` center computed
  from `base.with_bounding_box(...)` before calling
  `fill_surface_locked_zag`, keep the lock-region inputs unchanged, mirror each
  generated skeleton/skin polyline back inside the fill callback, and pass the
  original expolygon to the residual gap pass.

## Verification

New Native-backed parity case in
`crates/ares-cli/tests/orca_parity/sweep_parity/c3_lockedzag_symmetric.rs`
slices the tracked `tests/parity/non-symmetric-wedge.stl` with the stock Prusa
XL 5T profile and `sparse_infill_pattern=lockedzag`,
`symmetric_infill_y_axis=1` in both lanes and compares complete G-code and
reports against Native. Before this change the option has no effect on
lockedzag and the output differs from Native.

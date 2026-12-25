# Vertical-line intersection validation in rectilinear slicing

## OrcaSlicer boundary

- `src/libslic3r/Fill/FillRectilinear.cpp:938-956`,
  `slice_region_by_vertical_lines`: after sorting intersections and removing
  tangential vertex overlaps on every vertical scanline, each
  `SegmentedIntersectionLine` is validated:
  1. The intersection count is even (`(intersections.size() & 1) == 0`).
  2. Each outer span starts at `OUTER_LOW`, has a following intersection of
     kind `INNER_LOW` or `OUTER_HIGH`, skips any consecutive inner
     intersections (`INNER_LOW` or `INNER_HIGH`), and ends at an odd index
     `j` whose kind is `OUTER_HIGH` with either `i + 1 == j` or
     `intersections[j - 1].type == INNER_HIGH`.
  Any violation throws `InfillFailedException`.
- `src/libslic3r/Fill/FillRectilinear.cpp:2837`
  (`FillRectilinear::fill_surface_by_lines`), `:2945` (`make_fill_lines`),
  and `:3712-3734` (`FillSupportBase::fill_surface`): all call
  `slice_region_by_vertical_lines` and let `InfillFailedException` abort the
  surface fill.
- `src/libslic3r/Fill/FillBase.cpp:174`,
  `src/libslic3r/Support/SupportCommon.cpp:588`,
  `src/libslic3r/Support/TreeSupport.cpp:1392`, and
  `src/libslic3r/Support/TreeSupport3D.cpp:782`: catch
  `InfillFailedException` and emit no polylines for that surface.

This path is reached on strong tree support floors when descending hole
propagation (`Support/TreeSupport.cpp:2767`) attaches a hole wider than a
thin floor strip. Offsetting the strip inward in `ExPolygonWithOffset`
(`FillRectilinear.cpp:432`) leaves a clockwise outer polygon whose scanline
intersections arrive in `[OUTER_HIGH, OUTER_LOW]` order, failing the first
`OUTER_LOW` check and suppressing the invalid floor loop.

## Rust boundary

- `crates/ares-core/src/fill/rectilinear/segments.rs`,
  `populate_vertical_lines` (with helper `verify_vertical_lines` in
  `crates/ares-core/src/fill/rectilinear/segments/cleanup.rs`): previously
  returned all scanlines without checking the intersection sequence. It now
  validates every `SegmentedLine` with the exact upstream predicates and
  returns `Result<bool, ClipperError>`, where `Ok(false)` signals an invalid
  vertical-line sequence.
- `crates/ares-core/src/fill/rectilinear/surface.rs`, `fill_surface`, and
  `crates/ares-core/src/project_slice/raft/fills/support_base.rs`,
  `fill_surface`: the two callers of `populate_vertical_lines` abort and
  return empty polylines when validation returns `Ok(false)`.

## Included and deferred

Included: the scanline intersection validation of
`slice_region_by_vertical_lines` and empty-polyline abort in both
`populate_vertical_lines` callers (rectilinear/monotonic infill and
`FillSupportBase`).
Deferred: debug SVG export under `INFILL_DEBUG_OUTPUT`
(`FillRectilinear.cpp:960-985`) and `sample_grid_pattern`
(`FillRectilinear.cpp:3744`), which is kept separate in
`fill/multiline/vline.rs`.

Verification: `sweep_parity/large_models/rectilinear_vertical_line_validation.rs`
compares the complete output for a 72-triangle stepped cantilever on the
Prusa MK4 with strong tree supports, where a propagated hollow-trunk hole
produces a clockwise offset contour on a bottom support interface layer.

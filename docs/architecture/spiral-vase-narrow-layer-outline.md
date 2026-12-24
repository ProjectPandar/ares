# Spiral vase narrow layers: largest outline and smoothed-away line

## Upstream boundary

`PerimeterGenerator.cpp:1588-1626` builds the first outer offset for each
island in two groups: `offsets` with the normal external width and
`offsets_with_smaller_width` for narrow loops (`PerimeterGenerator.cpp:1596-1614`).
`m_spiral_vase` is initialised from the configured `spiral_mode`
(`PerimeterGenerator.hpp:147,177`). When spiral vase mode has more than one
outline across those groups, `PerimeterGenerator.cpp:1616-1626` keeps only
the largest-area contour: `keep_largest_contour_only(offsets)`, then if
`offsets` is empty keeps the largest in `offsets_with_smaller_width`, else
clears the smaller group.

`GCode/SpiralVase.cpp:185-202` clears a smoothed spiral segment whose adjusted
length is below `min_segment_length` (`line.clear()`), then still appends
`line.raw() + '\n'` at `:202`. A cleared line is therefore an empty output
line, not an omitted line.

## Rust destination

- `crates/ares-core/src/project_slice/perimeters/classic/top_split.rs`:
  after `first_outer::apply`, apply the largest-outline selection when
  `spiral_mode` is enabled, with the same normal-then-smaller fallback.
- `crates/ares-core/src/project_slice/perimeters/classic/prelude.rs` /
  `types.rs`: carry `spiral_mode` on `ClassicPreludeRecord` from the validated
  classic config. `slicedata/load/build/helpers.rs` constructs prelude records
  without a source print config and keeps it false.
- `crates/ares-core/src/gcode_spiral_vase/project.rs`: a smoothing rejection
  emits the cleared empty line that upstream's `line.raw()` produces.

## Included / deferred

Included: spiral-vase first-outline largest-contour selection for multi-outline
and narrow layers; the empty line from a cleared smoothed segment.

Deferred: last-digit E/XY precision in spiral vase output (separate residual
rows), and arachne's wall generator (spiral mode uses classic only).

## Verification

Both-lane parity test
`crates/ares-cli/tests/orca_parity/runner/sweep_spiral_vase_narrow.rs` slices
the upstream `extruder_idler.obj` (copied from `OrcaSlicer/tests/data`, which
CI does not check out) with the FLSun SR 0.4 nozzle profile and `spiral_mode=1`,
and compares the complete G-code (generator line normalized) against Native.

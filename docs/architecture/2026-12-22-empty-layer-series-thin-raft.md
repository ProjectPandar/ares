# Thin object with raft reaches missing layers error

## OrcaSlicer boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), from
`a45cd836d953db7bed32a258928c8087fbf4c654`
("fix: slicing crash on an object too thin for any layer with a raft",
#17013; cherry-picked from `59f0cc3806ab6424d081978fde331088c55d9f0f`):

- `src/libslic3r/PrintObjectSlice.cpp:865-868`
  `groupingVolumesForBrim` returns early when `layers.empty()` instead of
  calling `groupingVolumes` and reading `layers.front()`.
- `src/libslic3r/PrintObjectSlice.cpp:941-942,958-959` calls
  `groupingVolumesForBrim` and then throws the existing
  `SlicingError("No layers were detected. You might want to repair the model or check its size or thickness and retry.\n")`
  when `m_layers` is empty.
- `src/libslic3r/Slicing.cpp:723-726`
  `adjust_layer_series_to_align_object_height` returns `false` when
  `layer_series.empty()` instead of reading `layer_series.back()`. Precise Z
  height runs this adjustment while generating layers and from
  `Print::validate`.
- `tests/fff_print/test_printobject.cpp:165-181` covers a 20x20x0.002 mm cube
  with `layer_height=0.2`, `initial_layer_print_height=0.2`,
  `min_layer_height=0.07`, `raft_layers=0|2` and
  `precise_z_height=false|true`, and expects the missing layers error.

## Rust boundary

- `crates/ares-core/src/project_slice/layers.rs:121-128`
  `adjust_layer_pairs_to_object_height` already returns `Ok(false)` for an
  empty pair slice, matching `Slicing.cpp:723-726`.
- `crates/ares-core/src/project_slice/layers.rs:189-196`
  `planned_layers_with_zaa` currently rejects an empty pair slice with
  `InvalidInput("object layer pair series is empty")`. Remove that rejection
  so an empty pair series yields an empty `Vec<PlannedLayer>`.
- `crates/ares-core/src/project_slice/load_stages.rs:304-333`
  `prepare_post_top_empty_layers` already checks planned objects for zero
  layers and returns the typed `SliceError::Slicing` with the same
  `No layers were detected.` message plus plate index, layer height, wall
  loops and sparse infill density.
- `crates/ares-core/src/project_slice/gcode_emit/brim.rs:91-130` selects the
  first object layer with `filter(|layer| !layer.is_empty())` and returns no
  brim area when absent, so retaining empty planned layers introduces no
  unchecked first-layer access.
- Layer generation and height adjustment remain unchanged, including finite
  value checks, the progress check and the `Bad min Z value` guard.

## Verification

New public parity module
`crates/ares-cli/tests/orca_parity/direct_stl_slice/empty_layer_series_thin_raft.rs`,
attached from `direct_stl_slice.rs`.

The test writes a 20x20x0.002 mm binary STL, slices it with the Ender-3 machine,
process and filament profiles in both Native and Ares, and covers
`--raft-layers 0` and `2` with `--precise-z-height` absent and present, using
`--layer-height 0.2 --initial-layer-print-height 0.2 --min-layer-height 0.07
--slice 0 --outputdir out`.

Every combination expects Native and Ares to exit 156 (signed result code
-100), print `run found error, return -100, exit...\n` to stdout and
`No layers were detected. You might want to repair the model or check its size
or thickness and retry.\n\n` to stderr, leave only `result.json` in the output
directory, and produce identical normalized result reports. No normalization or
comparison exemption is added.

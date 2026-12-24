# C1: tower fit uses the prepared flush matrix and palette

## OrcaSlicer boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/OrcaSlicer.cpp:3857-4023`:

- Before plate/tower placement, the loader grows the filament palette when it
  is shorter than the filament count (`:3863-3874`), and computes/rebuilds
  `flush_volumes_matrix` from the final palette, support flags and flush
  dataset (`:3866-4022`), including resizing `flush_multiplier`.
- The later `estimate_wipe_tower_polygon` placement call
  (`OrcaSlicer.cpp:5795-5801`, and the single-plate fit at `:6480-6512`) runs
  after that block, so the tower footprint and fitted `wipe_tower_x`/`y` use
  the computed matrix, not the pre-load placeholder matrix.

Included: apply `flush_matrix::prepare` to the settings copy used by the
slice-time tower fit, before footprint computation and position fitting.
Deferred: arrange-job tower placement, unchanged.

## Rust boundary

- `crates/ares-core/src/plater/slice_tower_fit.rs:18-28,108-120` builds
  `DynamicPrintConfig` from `project.settings()` directly and calls
  `fit_slice_wipe_tower` in the CLI load/precheck path before
  `effective_config::phases::prepared_source` runs
  `options/flush_matrix/prepare`; the tower footprint therefore sees an
  unfilled/short flush matrix and lands at a different Y.
- Pass the load preparation context and overrides into the tower fit and
  prepare a cloned settings copy with `flush_matrix::prepare` before
  `tower_config`; keep validation and later plate application on the original
  project, whose prepared config is re-derived by the existing apply phase.

## Verification

New Native-backed parity case in
`crates/ares-cli/tests/orca_parity/sweep_parity/c1_tower_fit_flush.rs` slices
the tracked `tests/parity/counterbore-partiallybridge/straight-hole.stl` with
the stock Creality Ender-3 V2 0.4 nozzle profile, three `CR-PLA @Ender-3
V2-all` filament slots and `outer_wall_filament_id=2` in both lanes and
compares complete G-code and reports against Native. Before this change the
tower position differs by the unfilled flush matrix depth.

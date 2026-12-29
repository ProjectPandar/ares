# Retraction-aware tower filament accounting

## Source boundary

OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`), upstream
`767e4008` (`Fix incorrect prime tower filament use estimate for MMU3 and
similar printers config`):

- `GCodeProcessor.cpp:2553-2579`: `UsedFilaments::apply_retraction_tracking`
  holds per-filament volume retracted behind the nozzle, seeded with
  `parking_pos_retraction * area`, subtracts `extra_loading_move * area` on the
  first extrusion after a tool change, and returns only the volume pushed past
  the nozzle.
- `GCodeProcessor.cpp:3163-3178,3564-3581`: tracking is enabled only for a
  non-Bambu printer, `single_extruder_multi_material`, more than one filament,
  prime tower enabled, Type 2 tower and filament ramming enabled. It records
  `parking_pos_retraction` and `extra_loading_move`.
- `GCodeProcessor.cpp:5408-5453`: `volume_extruded_filament` is accumulated in
  double precision; with tracking enabled every non-flushing G1/G2/G3 E move
  (including retractions and wiping) updates the tracking state, and only the
  positive accounted volume reaches the model/support/wipe-tower caches.
  `process_filament_change` (`:7616`) marks the tool change for both the first
  select and later changes (`process_filaments(ToolChange)` at `:8288`).

## Rust boundary

- New `crates/ares-core/src/project_slice/gcode_emit/processor/retraction_tracking.rs`:
  `RetractionTracking::from_config`, `on_toolchange` and `apply` port the
  tracking state and condition; the condition reads the effective printer and
  process settings and the processor's `bbl_printer` limit.
- `processor/used_filaments.rs`: `UsedFilaments` owns the optional tracker,
  uses double-precision `area * delta_e` for extrusion volume, routes tracked
  positive accounted volume to the active role bucket, and skips tracking on
  flush moves while keeping the existing flush accounting. `tool_change`
  notifies the tracker; `estimate/session.rs` notifies it on the initial tool
  selection as upstream `process_filament_change` does.
- `estimate/fast_linear.rs` and `estimate/fast_arc.rs`: when tracking is
  enabled, E moves that are not positive XY extrusions (retractions, wipes)
  also call the used-filament handler so the retracted volume stays current;
  the regular motion accounting path already visits every motion block.

## Verification

`crates/ares-cli/tests/orca_parity/export_statistics/tower_retraction_tracking.rs`
slices `tests/parity/semm-ramming/R1.3mf` (non-Bambu, two filaments, SEMM,
Type 2 tower, ramming enabled) with `--export-statistics` and compares the
per-filament model, prime-tower and total volumes with official v2.5.5. The
same fixture with ramming disabled covers the toolchanger cache flush without
tracking.

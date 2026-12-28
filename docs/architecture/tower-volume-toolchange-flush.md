# Prime tower volume is flushed on tool change

## Source boundary

OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`), upstream
`b4f0b41b` (`Toolchanger prime tower accounting`):

- `GCodeProcessor.cpp:8217-8222`: `process_filaments(CustomGCode::ToolChange)`
  flushes the wipe-tower cache together with the model, support and total
  caches for the outgoing filament. Upstream v2.5.0 omitted the wipe-tower
  flush, so the outgoing filament's tower volume was credited to the next
  filament when `WIPE_TOWER_END` arrived.

## Rust boundary

`crates/ares-core/src/project_slice/gcode_emit/processor/used_filaments.rs`:
`UsedFilaments::tool_change` already flushes model, support and total caches
to the outgoing filament; it now also calls `flush_wipe_tower(filament)` before
resetting the physical nozzle. The existing `WIPE_TOWER_END` flush remains for
the tower extruded by the new filament.

## Verification

`crates/ares-cli/tests/orca_parity/export_statistics/toolchanger_tower_cache.rs`
slices `tests/parity/semm-ramming/R1.3mf` with `enable_filament_ramming=0`
(so retraction tracking is off) and `--export-statistics`: v2.5.0 credits the
first filament 4629.284 mm3 and the second 1320.593 mm3 of prime tower; v2.5.5
credits 4005.149 mm3 and 1944.728 mm3. The test compares the per-filament
prime-tower volumes with official v2.5.5.

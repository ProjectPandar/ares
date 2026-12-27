# Report Config Values After Mixed-Filament and Manual-Map Refusals

## Upstream Boundary

- `OrcaSlicer.cpp:6562-6912`: TPU, mixed-filament, manual/extruder-map (`-66`) and printable-filament refusals run before the report's print config values are copied.
- `OrcaSlicer.cpp:6926-6932`: `sliced_info.layer_height`, `wall_loops` and `sparse_infill_density` are populated from the global `m_print_config` only after those refusals and before `Print::apply`. A refused plate therefore records 0/0/0 for those three fields (or retains the previous plate's values under `--slice 0` when the report was already written by an earlier successful plate).

## Rust Destination

- `crates/ares-core/src/project_slice/state.rs`: keep the report-config snapshot computed after the volume checks and before plate settings, but write it to the caller's `SlicedPlate` only after `mixed_filament::check_plate` and `manual_filament::check` succeed.
- `crates/ares-core/src/project_slice/state/report.rs`: split `ReportConfig::write_config` from the full success report writer.
- `crates/ares-core/src/project_slice/state/validation.rs`, `state/entry.rs`: pass the CLI report into `apply_plate` instead of filling it from the `after_volume_checks` callback.

## Included Behavior

- Mixed-filament (`-69`, exit 187) and manual-map `-66` (exit 190) refusals keep 0/0/0 in `result.json` on the export-3mf slice route (`--slice 1 --export-3mf out.3mf`, both action orders) instead of leaking the current plate's layer height, wall loops and sparse infill density.
- Successful slices and post-apply failures keep the real values from the post-volume-check snapshot; `--slice 0` retains the prior completed plate's values on a later refusal.

## Deferred Behavior

- Other report value flows already covered by earlier slices remain unchanged.

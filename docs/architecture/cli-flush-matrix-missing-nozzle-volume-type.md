# Flush matrix rebuild with a short `nozzle_volume_type`

## Upstream observation

OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`) rebuilds the
flush matrix in `OrcaSlicer.cpp:4004-4072`. Unlike 2.5.0, it no longer copies
the raw `nozzle_volume_type` vector into `volume_types` and reads
`volume_types[eidx]` without a length check. It uses the per-nozzle
`new_nozzle_volume_type` vector (initialized at `:3482`, including the
command-line value) and `new_extruder_types[eidx]` when calling
`get_index_for_extruder` (`:4020-4026`), then clamps a missing or out-of-range
variant index to `0` (`:4026-4028`) after resizing `nozzle_flush_dataset_full`
to at least one entry (`:4017-4018`).

With two extruders and one stored `nozzle_volume_type` value, both heads now
use a defined per-nozzle type and the missing variant selects dataset entry 0
instead of reading past the vector. The old 2.5.0 out-of-bounds read is gone.

## Ares boundary

`crates/ares-core/src/options/flush_matrix/context.rs` and
`options/flush_matrix/preparation.rs` already derive per-nozzle volume types
and bound the `nozzle_flush_dataset` index with fallback to the first entry;
Ares follows the 2.5.5 bounded rule.

## Verification

Native output remains deterministic under `MALLOC_PERTURB_`. The
`h2c_auto_flush_h2c_thirteen_defined_xy` row now compares the bounded 2.5.5
behavior rather than the old undefined read.

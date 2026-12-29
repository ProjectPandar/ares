# Nozzle flow flush recalculation

OrcaSlicer 2.5.5 recalculates the flushing matrix in project values when a nozzle's
`nozzle_volume_type` changes. This slice ports that GUI seam.

## Upstream source boundary

- `Plater.cpp:1251-1314` (`get_min_flush_volumes`) reads the nozzle's minimum flush volume from
  `full_config()`. Before that, `Tab.cpp:2604-2609` calls `update_all_extruder_variants(extruder_idx)`
  and `auto_calc_flushing_volumes(-1, extruder_idx)`. `full_config()` has already passed through
  `DynamicPrintConfig::update_values_to_printer_extruders` (`PrintConfig.cpp:11702-11796`), so
  `nozzle_volume`, `retraction_distances_when_cut` and `long_retractions_when_cut` hold the value
  selected by `get_index_for_extruder` for that nozzle's current extruder type and flow type.
- `Plater.cpp:7004-7134` (`auto_calc_flushing_volumes` and
  `auto_calc_flushing_volumes_internal`) rewrites only the switched nozzle's block of
  `flush_volumes_matrix` in `project_config`. The other nozzle's block, including values edited in
  the Flushing volumes dialog, is kept; each subsequent flow switch recalculates the switched nozzle
  again, so calculated values remain when the flow returns to its earlier type.
- `WipeTowerDialog.cpp:273-290,568-593` writes dialog edits directly into project values, which is
  why a later flow switch replaces the edited cells of that nozzle.

## Ares destination

- `options/flush_matrix/calculation.rs::minimum_volumes` resolves the printer variant vectors
  through the same variant index as `nozzle_flush_dataset`; the raw per-nozzle index is used only
  when the project has no variant table.
- `plater/flushing_volumes.rs::recalculate_nozzle_flush` calls `initialize_nozzle` on the session
  project with the switched nozzle's new volume types and records a `SlotEdit::NozzleFlush` carrying
  the resulting matrix. `Project::apply_flush_matrix` replays that matrix on plater slices and saves.
- `PlaterSession::switch_nozzle_volume` runs the recalculation alongside the existing nozzle-count
  carry-over. The web sidebar already calls it from `setVolumeType`.

Included: GUI flow switches on plater sessions, single-colour filament slots, both slice and Save
Project outputs. Deferred: the CLI's whole-matrix rebuild (`OrcaSlicer.cpp:3905-4023`) and
multi-colour filament flush calculation, which this slice does not change.

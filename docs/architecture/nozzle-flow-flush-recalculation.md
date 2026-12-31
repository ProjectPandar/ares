# Nozzle flow flush recalculation

OrcaSlicer 2.5.5 recalculates the flushing matrix in project values when a nozzle's
`nozzle_volume_type` changes, and its command line rebuilds the matrix from the raw
configuration. This slice ports both seams and keeps their minimum-volume lookup apart.

## Upstream source boundary

- `Plater.cpp:1251-1314` (`get_min_flush_volumes`) reads the nozzle's minimum flush volume from
  its `full_config`. The GUI callers pass the variant-resolved configuration: `Plater.cpp:7059`
  and `WipeTowerDialog.cpp:391,631` run after `DynamicPrintConfig::update_values_to_printer_extruders`
  (`PrintConfig.cpp:11702-11796`), so `nozzle_volume`, `retraction_distances_when_cut` and
  `long_retractions_when_cut` hold the column of that nozzle's extruder type and flow type.
- `OrcaSlicer.cpp:3987` instead calls `get_min_flush_volumes(m_print_config, 0)`. `m_print_config`
  still holds the raw variant table there, so the command line reads raw entry 0 of those vectors
  whatever flow type nozzle 1 has.
- `Tab.cpp:2604-2609` calls `update_all_extruder_variants(extruder_idx)` and
  `auto_calc_flushing_volumes(-1, extruder_idx)` only when `auto_calculate_flush` is `"all"`.
- `Plater.cpp:7004-7134` (`auto_calc_flushing_volumes` and
  `auto_calc_flushing_volumes_internal`) rewrites only the switched nozzle's block of
  `flush_volumes_matrix` in `project_config`. The other nozzle's block, including values edited in
  the Flushing volumes dialog, is kept; each subsequent flow switch recalculates the switched nozzle
  again, so calculated values remain when the flow returns to its earlier type.
- `WipeTowerDialog.cpp:273-290,568-593` writes dialog edits directly into project values, which is
  why a later flow switch replaces the edited cells of that nozzle.

## Ares destination

- `options/flush_matrix/calculation.rs::minimum_volumes` takes the vector column index from its
  caller. `flush_matrix/preparation.rs::rebuild_matrix` passes `0` for the command line;
  `initialize_slot_on` and `table.rs::default_matrix`/`min_flush_volume` pass the variant column from
  `variant_index` for the plater and the dialog (falling back to the nozzle index when the project
  has no variant table).
- `plater/flushing_volumes.rs::recalculate_nozzle_flush` calls `initialize_nozzle` on the session
  project with the switched nozzle's new volume types and records a `SlotEdit::NozzleFlush` carrying
  the resulting matrix. `Project::apply_flush_matrix` replays that matrix on plater slices and saves.
- `PlaterSession::switch_nozzle_volume` takes `recalculate: bool` and runs the recalculation only
  when it is true. The wasm method and the JS wrapper carry the same flag. The web app currently
  passes `true`; when the Preferences dialog (TODO 716) and this branch meet, W33 connects it to
  `currentPreferences().autoCalculateFlush === "all"` (`Tab.cpp:2607`).

Included: GUI flow switches on plater sessions, the command line's raw-column flush rebuild, both
slice and Save Project outputs. Deferred: the CLI's whole-matrix rebuild for multi-colour filament
flush calculation, which this slice does not change.

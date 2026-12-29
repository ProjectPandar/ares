# Type 2 final unload when the tower stops short

## Source boundary

OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`), `src/libslic3r/Print.cpp:5673-5696`:
after `WipeTower2::generate`, the final purge is emitted when the tool ordering
ends with a tower layer (`wipe_tower_partitions > 0`). If the tower stops below
the last printed layer (`wipe_tower_partitions == 0`), v2.5.5
(`a4faf61d` + `0153b74f`) still emits the final unload only for
`single_extruder_multi_material`, at the object's top layer
(`set_layer(last.print_z, layer_height)`), so the single-extruder MMU unloads
the last filament without descending into the part. Without SEMM the final
purge only rams and would print in mid-air, so it is skipped.

## Rust boundary

`crates/ares-core/src/project_slice/gcode_emit/wipe_tower/data.rs`:
the generated Type 2 `final_purge` selects the same two branches:
`wipe_tower_partitions > 0` keeps the existing layer-finish/lift rule;
`wipe_tower_partitions == 0 && single_extruder_multi_material` sets the layer
to the object's top `print_z` with its layer height and emits `tool_change(None)`;
otherwise no final purge is emitted.

## Verification

`crates/ares-cli/tests/orca_parity/wipe_tower2_final_purge.rs`:
`slice_fixture("tests/parity/mk4-layer-change/mk4base.3mf", ...)` compares
the print tail and `filament used [mm]` footer with official v2.5.5 for the
short tower with SEMM on (final unload emitted) and the control with
`single_extruder_multi_material=0` (skipped).

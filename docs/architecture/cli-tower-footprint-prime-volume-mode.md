# Prime volume mode in the wipe tower footprint

The wipe tower fit at `OrcaSlicer.cpp:6480-6512` sizes the tower from
`estimate_wipe_tower_footprint` (`GCode/WipeTowerEstimate.cpp:86-245`). For a
Bambu Lab printer the tower is Type1 and its purge stack uses
`prime_volume_mode` (`GCode/WipeTowerEstimate.cpp:166-169`): `Saving` gives
every filament a 15 mm³ prime volume instead of the configured 30 mm³, so the
tower is narrower and its `wipe_tower_y` clamp differs.

Native reads the mode from the loaded full config (`m_print_config` already
holds the saved and applied `prime_volume_mode`). Ares builds the estimate's
`DynamicPrintConfig` from the typed `ProjectSettings` serialization
(`project_slice/gcode_emit/wipe_tower/estimate/config.rs`). The runtime
options serializer emitted the older print keys but omitted
`prime_volume_mode`, `flush_multiplier_fast` and `group_algo_with_time`, so
every footprint read the registry default `Default` even when the project or a
CLI override set `Saving` or `Fast`.

Serializing those three declared `ProjectPrintSourceOptions` fields in the
runtime options map restores the applied mode to the footprint. The exported
`project_settings.config` still bans `prime_volume_mode` and
`flush_multiplier_fast` from the applied config block and reinserts their raw
values, so it is unchanged.

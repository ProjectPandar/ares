# Static retraction overrides use variant slots

`Print::apply` derives `filament_map_2` before merging the per-filament
retraction overrides (`Print.cpp:4693-4724,4729-4762`). For each filament it
maps the filament's physical extruder and nozzle volume to the matching
`print_extruder_variant` column with
`get_index_for_extruder(filament_map[i], "print_extruder_id", extruder_type,
nozzle_volume_type, "print_extruder_variant")`; a failed lookup keeps
`filament_map[i] - 1`. `apply_override` (`Config.hpp:767-813`) uses that slot
index when a `filament_*` override entry is `nil` and the machine default must
be kept. The default vectors are per printer variant, not per physical
extruder: a two-variant head owns two adjacent entries.

Ares' static `project_config_views::retract::apply` passed
`filament_map[i] - 1` directly as the default slot. On a two-variant printer
this picks the wrong entry for the second head (or any head whose variant
column is not its extruder index), so `retraction_speed`, retraction lengths
and related nil overrides read another variant's value. Compute the same
variant slot list as `Print::apply` (including `filament_volume_map` when the
nozzle inventory provides extra volume columns) and pass it to the nullable
override merge. The dynamic per-slot path already used explicit machine slot
indices and is unchanged.

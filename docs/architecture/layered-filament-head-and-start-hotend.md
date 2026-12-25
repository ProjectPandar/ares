# Heads and nozzles that follow the layer

With `--enable-filament-dynamic-map=1`, OrcaSlicer v2.5.0 (`40ecc66f78`) plans a filament-to-nozzle map per layer. Two different values describe the head of a filament:

- the print-wide head, `Print::get_extruder_id` (`src/libslic3r/Print.cpp:5014`), read from the map of the first layer;
- the writer's head, `Extruder::extruder_id` (`Extruder.cpp:39-46`), read from the map that `GCode::update_layer_related_config` (`GCode.cpp:10900`) installs before the print (`:3421`) and after the `change_layer` of every printed layer (`:6733`). The final purge (`:2174`) and the belt brim band (`:6231`) also call `change_layer`, but do not install a map.

Ares used the print-wide head for both. This slice ports the writer's head and the start values that belong to it.

## Included

| Upstream | Behavior | Ares |
| --- | --- | --- |
| `GCode.cpp:3759-3767,11409-11414` | `current_extruder` and `current_hotend` hold the initial filament from file start, and the incoming filament from the first `filament_start_gcode` after a change | `machine/first_filaments/export.rs`, `tool_transition.rs` |
| `GCode.cpp:1186-1192` | the Type1 `filament_end_gcode` prints the outgoing filament's nozzle on that layer (already ported, covered here with a per-layer plan) | `wipe_tower/type1/templates.rs` |
| `GCode.cpp:1579-1582` | every Type1 tower block sets `current_nozzle_id` and `current_hotend` to the nozzle of its filament on that layer, also a block without a filament change | `motion/tool_selection.rs`, `wipe_tower/type1/emit.rs` |
| `GCode/ToolOrdering.cpp:1337-1395` | `first_filaments` and `first_non_support_filaments` resolve the head per layer when the ordering's own plan moves a filament; an object of a sequential print uses its own plan and layer numbers (`Print.cpp:3745-3775`, `GCode.cpp:3608-3645`) | `machine/first_filaments.rs`, `tool_ordering/filament_group/sequential.rs` |
| `Extruder.cpp:48-130` | the shared E position and retraction are indexed by the writer's head | `motion/extruder_registry.rs` |
| `GCode.cpp:6552,6570,7433` | `curr_physical_extruder_id` in `time_lapse_gcode` and `wrapping_detection_gcode` | `timelapse.rs` |
| `GCode.cpp:1278,1295-1298,11167,11232-11237` | `old_extruder_variant` and the flush volumes compare the writer's old head with the print-wide new head | `tool_transition/change/dynamic/` |
| `GCode.cpp:7517,7550,8219,9979` | the photo-head checks keep the print-wide head | `tool_transition.rs`, `emit_helpers.rs`, `layers/farthest.rs` |
| `GCode.cpp:1395-1407,11283-11302,11433-11452` | a tower interface temperature replaces the incoming filament's entry in `temperature`, `nozzle_temperature`, `first_layer_temperature` and `nozzle_temperature_initial_layer`; the Type1 change template gets only `temperature` and `first_layer_temperature`. The lists have one value for each filament, also when the project saves fewer | `tool_transition/temperature.rs`, `wipe_tower/type1/dynamic.rs` |
| `GCode.cpp:5083,6188,6633`, `Print.cpp:5155-5190` | the process setting columns (speeds, accelerations, jerks, flow ratios) follow the nozzle of the filament on the layer with the id of the first object layer, or of the first support layer; a belt brim band uses layer 0. The ids start again with each object of a sequential print | `motion/tool_selection.rs`, `layers/cooling_result.rs` |
| `GCodeWriter.cpp:810,1674`, `PrintConfig.cpp:140` | the travel speeds use the writer's head at the last filament change, also when the filament moves later without a change | `motion/tool_selection.rs`, `motion/options/build.rs` |
| `Extruder.cpp:256`, `GCode.cpp:2183,8561,11646` | travel slope, nozzle diameter and extruder offset use the writer's head | `motion/options/build/`, `offset.rs` |
| `Print.cpp:4760-4908`, `PrintConfig.cpp:11967-12085`, `Config.hpp:806-809` | dynamic per-layer nozzle grouping expands `filament_options_with_variant` and `filament_self_index` by each filament's used `(extruder_type, nozzle_volume_type)` pairs, resolving `nil` retract overrides against the 0-based machine slot | `options/project_variants/filament_dynamic.rs`, `options/project_config_views/`, `tool_ordering/filament_group/mod.rs` |
| `GCode.cpp:5067-5081,6633-6637,11052,11386`, `Extruder.cpp:25,31-35,205-253`, `GCodeWriter.cpp:910,943,1096-1105` | live filament settings read `get_filament_config_index` while `Extruder::m_config_index` drives retraction, lift limits, and wipe-retract lengths (updated at layer entry and `set_extruder`, not by Type1 `append_tcr`); lifted XY travels rebase `m_lifted` across all callers | `motion/extruder_registry.rs`, `motion/tool_selection.rs`, `motion/options/build/`, `motion/path/start_travel/approach/move_emit.rs`, `layers/drive.inc` |
| `GCode.cpp:4060,4129,6734,10921-10988`, `CoolingBuffer.cpp:768` | variant-remapped placeholder arrays, pressure advance, temperatures, flush/exhaust settings, and part/aux fan speeds follow the layer's filament column (keeping `temperature` un-remapped per `GCode.cpp:3780`) | `placeholders/variant_params.rs`, `cooling/`, `pressure_advance.rs`, `adaptive_pa.rs`, `machine/`, `tool_transition/`, `wipe_tower/` |
| `GCode/ToolOrdering.cpp:1799-1805,2080-2255,3018-3063`, `Print.cpp:3745-3803,5057-5072` | two-head non-Bambu printers with `enable_filament_dynamic_map=1` use the fixed head map (`i` for `i < heads`, else `master_extruder_id - 1`) inside combo-range dynamic planning and per-object sequential planning; three or more heads are refused because Native's `refine_groups_by_Nozzle_State` indexes `unprintable_filaments[ext_id]` past its size-2 vector (`FilamentGroupUtils.cpp:197`, `ToolOrdering.cpp:1982`) | `tool_ordering/recommend.rs`, `tool_ordering/filament_group/mod.rs`, `tool_ordering/filament_group/dynamic/mod.rs` |

`LayeredNozzleGroupResult` (`tool_ordering/layered_group.rs`) is the only source for a head or nozzle on a layer. Without a per-layer plan the writer's heads never change. One difference remains for other prints: after a filament change within a layer Ares kept the travel speed of the previous head, so a print with two heads and different travel speeds changes.

## Refused upstream undefined behavior

- Dynamic per-layer planning on non-Bambu printers with three or more heads (`heads >= 3`): `FilamentGroupUtils::collect_unprintable_limits` (`FilamentGroupUtils.cpp:197`) always resizes `unprintable_limits` to 2, and `refine_groups_by_Nozzle_State` (`ToolOrdering.cpp:1982`) indexes `ctx.model_info.unprintable_filaments[ext_id]` without bounds checking. Ares refuses `heads > 2` in `check_scope` rather than porting out-of-bounds access.

## Verification

The tests slice saved projects through the public API and the CLI with Native in both comparison modes and compare the complete G-code. Every custom G-code setting prints the values above. The process settings, travel speeds, extruder offsets, travel slopes, and per-variant filament settings (temperatures, flow, volumetric speed, retraction, wipe, z-hop with `nil` slot fallbacks, pressure advance, and cooling fans) have a different value for each column or head, across both H2C/H2D layer-by-layer and sequential prints. Generic two-head printers are covered with `--enable-filament-dynamic-map=1` (by-layer with and without a prime tower, and by-object sequential) as well as without the option. The interface temperature is also compared on single-head printers with both tower types and one saved temperature for three filaments.

# CLI config chain 8: small load and header residuals

Upstream boundaries:
- `OrcaSlicer/src/libslic3r/Config.hpp:96-116` (`ConfigHelpers::looks_like_enum_value`,
  `enum_looks_like_true_value`), `:844-858,920-958,974-983` (float stream
  serialization), `:1030-1052` (`ConfigOptionInt::deserialize`),
  `:1116-1136` (`ConfigOptionIntsTempl::deserialize`), `:1828-1850`
  (`ConfigOptionBool`), `:2016-2043`
  (`ConfigOptionBoolsTempl::deserialize_with_substitutions`).
- `OrcaSlicer/src/libslic3r/Config.cpp:630-710` (`set_deserialize_raw`),
  `:875-1171` (`load_from_json`, key loop and exception boundary),
  `:1095-1171` (post-loop `different_settings_to_system` repair and
  `handle_legacy_composite`).
- `OrcaSlicer/src/OrcaSlicer.cpp:6973-6980` (`final_filament_maps` grow and
  single-extruder reset) and `src/libslic3r/PrintConfig.cpp:11860-11870`
  (grow-only `filament_map` resize).
- `OrcaSlicer/src/libslic3r/GCode.cpp:4271-4273` (header
  `filament_density.serialize()`).
- `OrcaSlicer/src/OrcaSlicer.cpp:1894-1899` (BBL-family collection defaults),
  `:3516-3547` (`filament_self_index` regeneration), `:4248,4544-4690,5580`
  (wipe-tower recenter after a bed change).

## Included

- Scalar integer deserialization accepts the `istringstream >> int` prefix
  (`3abc`, `3,7`, `3.7`, leading whitespace, `+5`, `-7`); overflow
  (`99999999999`) and empty input fail rather than clamping.
- Bool-vector substitutions use the existing
  `normalize_unknown_wire_substitutions` implementation (also called by
  preset-file sanitization): enum-like words substitute to the option default;
  `nil` in a non-nullable bool vector throws; non-enum tokens fail.
- Project 3MF settings reproduce the `load_from_json` exception boundary for
  scalar conversion failures: keys before the failing key (sorted key order)
  remain, the failing key keeps its default, later keys are skipped, and the
  post-loop `different_settings_to_system` repair and
  `handle_legacy_composite` are skipped. Preset files (`--load-settings` /
  `--load-filaments`) treat the same failure as an error (`-1`).
- Scalar numeric normalization keeps the accepted numeric prefix text, so a
  preset/3MF double keeps its full value (`outer_wall_line_width`,
  `outer_wall_speed`, `default_acceleration`) until serialization; only the
  integer spelling is canonicalized to its `int` value.
- Empty numeric vectors are rejected by the generic numeric-vector parser;
  only the loaded-config validation of `filament_diameter` treats `[]` as an
  empty list (the other callers index or validate non-empty slots).
- Bool/vector deserialization pushes each good token before a later invalid
  token and stops the embedded key loop at that key; a bad first token leaves
  the list empty (`Config.hpp:932-958,1116-1136,1153-1159,2016-2043`). The
  load is not refused for a bad bool token; `--export-settings`, `--export-3mf`
  and `--info` write the empty list (`ConfigOptionBoolsTempl::serialize()` is
  empty for an empty vector, `Config.hpp:1994-2003`). An interrupted empty
  `Floats` vector exports as `[]` rather than taking the `Config.cpp:966` zero
  for a JSON `[]`; explicit empty arrays keep that zero.
- Every command-line BBL-family 3MF creates the missing collection defaults at
  `OrcaSlicer.cpp:1894-1899` once in the project-settings load path
  (`upward_compatible_machine`, `print_compatible_printers`,
  `different_settings_to_system`, `printable_area`); non-CLI
  `load_project`/`load_project_with` leave the raw map untouched.
  `wipe_tower_x/y` are supplied by the full FFF defaults
  (`OrcaSlicer.cpp:4252-4262`) before the bed recenter and before export writes.
  An interrupted embedded load skips `filament_self_index` regeneration and
  keeps Native's `["1"]`; an explicit empty `filament_self_index` still refuses
  on slice. A bed shrink recenters the wipe tower at export
  (`wipe_tower_x/y` `15/220 -> 5/210`, `150 -> 44.0998/140.947`, etc.).
- Slicing reads per-extruder/per-filament lists by index (`get_at` reads
  `values.front()`, `Config.hpp:1992`, undefined behaviour on an empty vector),
  so Ares refuses an empty vector with `option <key> is empty after
  deserialization; Native reads an empty vector (undefined behaviour)` only
  when the upstream read condition holds (full table below). The refusal is
  split by where Native reads the list: interrupted loads refuse their emptied
  key before validation can read the dropped suffix; printer variant-column
  keys (including `print_extruder_id`) refuse after the 238 range check when
  variants materialize (`two-categories.3mf`); the remaining keys refuse after
  `Print::validate`, just before lists are read, so range and mixed-temperature
  checks keep Native's exit code. Conditional readers: `filament_is_support`
  and `filament_soluble` slice with a single filament, no support and no wipe
  tower; `filament_ramming_parameters` and `filament_cooling_moves` read only
  for an active Type2 tower with `single_extruder_multi_material` (BBL Type1
  towers and single-filament non-towers slice); `print_extruder_id` slices when
  printer variant columns do not materialize because
  `get_index_for_extruder` uses `generated_extruder_id` when the id list is
  empty; `filament_self_index` slices when variant expansion regenerates it;
  `adaptive_pressure_advance_overhangs` reads only when adaptive PA and
  `enable_pressure_advance` are both true; `filament_multitool_ramming_flow`/
  `volume` read only for a Type2 tower without SEMM. `[]` on Floats/Percents
  vectors becomes `[0]` before slicing (`Config.hpp:937-940`), so those keys
  follow Native's default-zero behavior. Seven variant-column keys accepted on
  `two-region-prism.3mf` (`long_retractions_when_cut`, `nozzle_flush_dataset`,
  `nozzle_type`, `retract_lift_enforce`, `retract_when_changing_layer`, `wipe`,
  `z_hop_types`) exit 0 with base-equal G-code; exports keep writing the empty
  list.
- The custom `change_filament_gcode` prefix retract calls
  `retract(false, false, LiftType::SpiralLift, true)` (`GCode.cpp:11348`), so
  its `needs_lift` gate is `toolchange == false`: a `filament_retraction_length`
  or `retraction_length` that resolves to zero (including JSON `[]` -> `[0]`)
  emits neither retraction nor lift, matching Native's toolchange G-code.
- `AdaptivePAProcessor` short-circuits before reading overhangs when adaptive
  PA is disabled (`GCode.cpp:9790`), and Type1 `WipeTower::set_extruder` reads
  `filament_tower_interface_print_temp` and pre-extrusion distances only when
  `enable_tower_interface_features` is set, otherwise using the nozzle
  temperature and zero distances (`WipeTower.cpp:2211-2219`).
- A numeric vector item that is empty inside a non-empty wire is a typed load
  refusal (`option <key> has an empty numeric element; Native reads an
  uninitialized value (undefined behaviour)`): `ConfigOptionFloatsTempl` /
  `ConfigOptionIntsTempl` call `iss >> value` on the empty item and push the
  uninitialised `value` (`Config.hpp:932-958,1116-1136`). A wholly empty wire
  is defined and kept: floats push one `0` (`Config.hpp:937-940`), ints push
  nothing; a trailing empty item after the final comma is ignored. Non-nullable
  `nil` still throws and interrupts at that key with the parsed prefix.
- `--export-3mf` writes scalar values with the same canonical wire form as
  `--export-settings`; an interrupted embedded load writes an empty
  `upward_compatible_machine` instead of filling it from the retained preset.
- `filament_map` validation and materialization use the logical filament count
  already computed by the variant expansion path; trailing entries beyond the
  logical filament count are truncated by `normalize_cli_filament_map` (both
  one-nozzle and two-nozzle projects covered).
- G-code header `filament_density` and `filament_diameter` serialize with the
  C++ `ConfigOptionFloatsTempl::serialize` six-significant-digit defaultfloat
  form, using the existing `format_number` helper.

## Deferred

- Lists outside the guarded crash/panic sets keep the base/default behavior.
- Mixed-type array policy and ARD-0108 pure lexical `decodeConfigValue`
  behavior are unchanged; substitutions stay on the load paths.
- GUI preset updater paths and multi-extruder grouping beyond the shared
  logical-count normalization are unchanged.

Existing Ares decode/deserialization/cardinality/header helpers remain the
temporary compatibility shell around these upstream `Config` / `PrintConfig` /
`GCode` slices; the chain replaces only the branches above.

## Empty slicing/variant vector read table

Each row lists the upstream read site and condition used by the guard, then
official Native 2.5.0 (`--debug 0 --slice 0 --outputdir out in.3mf`) exit
codes with that key set to `[]` once in a project where the condition holds
and once where it does not (always-read keys have no non-reading project).
Float/percent vectors reach `ConfigOptionFloatsTempl::deserialize` with the
empty string and push `0` (`Config.hpp:937-940`), so `[]` is `[0]` before
slicing; those rows slice as the native zero/default instead of refusing.

| key | upstream read | condition | Native empty reading | Native empty non-reading |
| --- | --- | --- | --- | --- |
| `adaptive_pressure_advance_overhangs` | GCode.cpp:9790 | Bools; read when adaptive PA and enable PA are true | 0 (ender3 + both enabled) | 0 (ender3 disabled) |
| `deretraction_speed` | Extruder.cpp:237; GCodeProcessor.cpp:6417 | Floats ([] -> [0]); read on every retract/unretract | 0 (ender3) | - (always) |
| `dont_slow_down_outer_wall` | CoolingBuffer.cpp:374 | Bools; read in layer cooling parse | 0 (two-region) | - (always) |
| `enable_pressure_advance` | GCode.cpp:4558,11480; AdaptivePAProcessor.cpp:54 | Bools; read per filament at PA setup | 0 (two-region) | - (always) |
| `extruder_offset` | GCode.cpp:11663; GCodeProcessor.cpp:3197 | Points; read per filament in GCodeProcessor::process_start | 0 (two-region) | - (always) |
| `extruder_type` | PrintConfig.cpp:11649,11681; Print.cpp:4709 | Enums; read whenever extruder options exist | -11 (two-region) | - (always) |
| `fan_max_speed` | CoolingBuffer.cpp:808 | Floats ([] -> [0]); read in layer cooling parse | 0 (two-region) | - (always) |
| `fan_min_speed` | CoolingBuffer.cpp:769 | Floats ([] -> [0]); read in layer cooling parse | 0 (two-region) | - (always) |
| `filament_cooling_moves` | WipeTower2.cpp:1168 | Ints; read only for active Type2 tower with SEMM (WipeTower.cpp:2106 is #if 0) | 0 (two-region) | 0 (two-categories / ender3) |
| `filament_density` | GCodeProcessor.cpp:3209; Extruder.cpp:189 | Floats ([] -> [0]); read per filament every slice | 0 (two-region) | - (always) |
| `filament_diameter` | GCodeProcessor.cpp:3207; Extruder.cpp:184 | Floats ([] -> [0]); read per filament; empty fails validate | 238 (two-region) | - (always) |
| `filament_end_gcode` | GCode.cpp:1186,4867 | Strings; read at end/toolchange | 0 (two-region) | - (always) |
| `filament_is_support` | GCode.cpp:7085; ToolOrdering.cpp:1367,1397,1600,3376,3387,3438; WipeTower.cpp:2090; WipeTower2.cpp:1145 | Bools; read with support, wipe tower, or more than one filament | 0 (two-region) | 0 (ender3) |
| `filament_max_volumetric_speed` | GCode.cpp:762,9569,9647 | Floats ([] -> [0]); read per extrusion | 0 (two-region) | - (always) |
| `filament_minimal_purge_on_wipe_tower` | WipeTower2.cpp:1148; Print.cpp:5546,5553 | Floats ([] -> [0]); read for Type2 tower | 0 (two-region) | 0 (two-categories) |
| `filament_multitool_ramming_flow` | WipeTower2.cpp:1209 | Floats ([] -> [0]); read for Type2 tower without SEMM | 0 (two-region SEMM 0) | 0 (two-region SEMM 1) |
| `filament_multitool_ramming_volume` | WipeTower2.cpp:1208 | Floats ([] -> [0]); read for Type2 tower without SEMM | 0 (two-region SEMM 0) | 0 (two-region SEMM 1) |
| `filament_ramming_parameters` | WipeTower2.cpp:1196 | Strings; read only for active Type2 tower with SEMM (WipeTower.cpp:2194 is #if 0) | 0 (two-region) | 0 (two-categories / ender3) |
| `filament_self_index` | ToolOrdering.cpp:1324; Print.cpp:4958-4968 | Ints; direct values[i] read unless filament variant expansion runs | -11 (ender3) | 0 (two-categories) |
| `filament_soluble` | GCode.cpp:6985,7050,7076,7080; ToolOrdering.cpp:3376,3387,3396,3434; WipeTower.cpp:2088; WipeTower2.cpp:1144 | Bools; read with support, wipe tower, or more than one filament | 0 (two-region) | 0 (ender3) |
| `filament_start_gcode` | GCode.cpp:4431,11018,11425 | Strings; read at filament start/toolchange | 0 (two-region) | - (always) |
| `filament_tower_interface_print_temp` | WipeTower.cpp:2212; WipeTower2.cpp:1150; GCode.cpp:1386,1768,11278 | Ints; read on toolchange or Type2 SEMM tower | 0 (two-categories) | 0 (ender3) |
| `filament_type` | GCodeProcessor.cpp:3161 | Strings; read per filament in GCodeProcessor::process_start | -11 (two-region) | 0 (ender3) |
| `max_layer_height` | Slicing.cpp:49 | Floats ([] -> [0]); read per nozzle every slice | 0 (two-region) | - (always) |
| `min_layer_height` | Slicing.cpp:40 | Floats ([] -> [0]); read per nozzle every slice | 0 (two-region) | - (always) |
| `nozzle_diameter` | GCodeProcessor.cpp:3162; ToolOrdering.cpp:1512 | Floats ([] -> [0]); read per nozzle; empty fails validate | 238 (two-region) | - (always) |
| `nozzle_temperature` | GCodeProcessor.cpp:3202; GCode.cpp:530,1329 | Ints; read per filament at temperature setup | 0 (ender3) / -11 (two-region) | - (always) |
| `nozzle_temperature_initial_layer` | GCodeProcessor.cpp:3201; GCode.cpp:531,1329 | Ints; read per filament at temperature setup | 0 (ender3) / -11 (two-region) | - (always) |
| `nozzle_temperature_range_high` | GCodeProcessor.cpp:3202; Print.cpp:1882; WipeTower2.cpp:1152 | Ints; read per filament in compatibility/tower paths | 0 (ender3) / -11 (two-region) | - (always) |
| `nozzle_temperature_range_low` | Print.cpp:1881 | Ints; read per filament in compatibility check | 0 (ender3) / -11 (two-region) | - (always) |
| `nozzle_volume_type` | PrintConfig.cpp:11650,11682; Print.cpp:4710 | Enums; read in update_values_to_printer_extruders | -11 (two-region) | - (always) |
| `pressure_advance` | AdaptivePAProcessor.cpp:269; GCode.cpp:4560,11484 | Floats ([] -> [0]); read when enable_pressure_advance is true | 0 (ender3 + enabled) | 0 (ender3 disabled) |
| `print_extruder_id` | PrintConfig.cpp:10869,11604,12026; Print.cpp:4723; PrintApply.cpp:1627 | Ints; read when printer variant columns materialize; empty id uses generated fallback | -11 (two-categories) | 0 (two-region) |
| `retract_after_wipe` | Extruder.cpp:212; GCode.cpp:561 | Percents ([] -> [0]); read only when wipe is enabled with a wipe path | 0 (two-region) | 0 (ender3 wipe=0) |
| `retract_before_wipe` | Extruder.cpp:205; GCode.cpp:561 | Percents ([] -> [0]); read only when wipe is enabled with a wipe path | 0 (two-region) | 0 (ender3 wipe=0) |
| `retract_length_toolchange` | Extruder.cpp:248; GCode.cpp:1327,11124 | Floats ([] -> [0]); read on toolchange | 0 (two-region) | 0 (ender3) |
| `retract_lift_above` | GCodeWriter.cpp:911,944 | Floats ([] -> [0]); read in lazy/eager lift | 0 (two-region) | - (always) |
| `retract_lift_below` | GCodeWriter.cpp:912,945 | Floats ([] -> [0]); read in lazy/eager lift | 0 (two-region) | - (always) |
| `retract_restart_extra` | Extruder.cpp:243; GCodeProcessor.cpp:6416 | Floats ([] -> [0]); read on retract/unretract | 0 (two-region) | - (always) |
| `retract_restart_extra_toolchange` | Extruder.cpp:253 | Floats ([] -> [0]); read on toolchange | 0 (two-region) | 0 (ender3) |
| `retraction_distances_when_cut` | GCode.cpp:1585,3005,3776,11029,11417 | Floats ([] -> [0]); read at placeholders every slice; empty fails validate | 238 (two-region) | - (always) |
| `retraction_length` | GCodeProcessor.cpp:6403; Extruder.cpp:217; GCode.cpp:1325,11123 | Floats ([] -> [0]); read per retraction | 0 (two-region) | - (always) |
| `retraction_minimum_travel` | GCode.cpp:10533,10716 | Floats ([] -> [0]); read on every travel decision | 0 (two-region) | - (always) |
| `retraction_speed` | GCodeProcessor.cpp:6404; Extruder.cpp:227; GCode.cpp:584 | Floats ([] -> [0]); read per retraction | 0 (two-region) | - (always) |
| `slow_down_for_layer_cooling` | CoolingBuffer.cpp:370 | Bools; read in layer cooling parse | 0 (two-region) | - (always) |
| `slow_down_layer_time` | CoolingBuffer.cpp:371 | Floats ([] -> [0]); read in layer cooling parse | 0 (two-region) | - (always) |
| `slow_down_min_speed` | CoolingBuffer.cpp:372 | Floats ([] -> [0]); read in layer cooling parse | 0 (two-region) | - (always) |
| `travel_slope` | Extruder.cpp:260; Print.cpp:1260 | Floats ([] -> [0]); read on lift/validation; empty fails validate | 238 (two-region) | - (always) |
| `wipe_distance` | GCode.cpp:578,699; WipeTower2.cpp:1226 | Floats ([] -> [0]); read with wipe enabled or on a tower | 0 (two-region) | 0 (ender3 wipe=0) |
| `z_hop` | GCodeWriter.cpp:914,947; Extruder.cpp:222; GCode.cpp:4689,10781 | Floats ([] -> [0]); read on lift/park | 0 (two-region) | - (always) |
| `long_retractions_when_cut` | GCode.cpp:1586,3004,3777,11030,11418 | Bools; printer variant key, read when printer variants materialize | -11 (two-categories) | 0 (two-region) |
| `nozzle_flush_dataset` | OrcaSlicer.cpp:3953; PrintConfig.cpp:11955 | IntsNullable; printer variant key, read when printer variants materialize | -11 (two-categories) | 0 (two-region) |
| `nozzle_type` | GCodeProcessor.cpp:3189 | Enums; printer variant key, read when printer variants materialize | -11 (two-categories) | 0 (two-region) |
| `retract_lift_enforce` | GCode.cpp:10866 | Enums; printer variant key, read when printer variants materialize | -11 (two-categories) | 0 (two-region) |
| `retract_when_changing_layer` | GCode.cpp:7416,8200,8222,8466 | Bools; printer variant key, read when printer variants materialize | -11 (two-categories) | 0 (two-region) |
| `wipe` | GCode.cpp:10846 | Bools; printer variant key, read when printer variants materialize | -11 (two-categories) | 0 (two-region) |
| `z_hop_types` | GCode.cpp:1209,1734,6726,8467 | Enums; printer variant key, read when printer variants materialize | -11 (two-categories) | 0 (two-region) |

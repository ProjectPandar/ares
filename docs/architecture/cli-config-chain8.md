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
`values.front()`, `Config.hpp:676-682`, undefined behaviour on an empty vector)
or `PrintConfig`/compatibility code reads a missing column; Ares refuses an
empty vector with `option <key> is empty after deserialization; Native reads an
empty vector (undefined behaviour)` only where Native actually crashes in the
tested project (`extruder_type`, `nozzle_volume_type`, variant-column keys when
printer variants materialize, `filament_self_index` without variant expansion,
and single-nozzle multi-filament compatibility reads of `filament_type` and
`nozzle_temperature`/range bounds where `Print::check_multi_filament_valid`
segfaults). Every key where Native prints exits 0 is sliced and compared with
Native instead of refused: `filament_is_support`/`filament_soluble` always
slice (including support, wipe tower, multiple filaments and `h2c`),
`extruder_offset`/`filament_start_gcode`/`filament_end_gcode`,
`filament_cooling_moves`/`filament_ramming_parameters`/`filament_tower_interface_print_temp`,
`dont_slow_down_outer_wall`/`enable_pressure_advance`/`slow_down_for_layer_cooling`,
and `nozzle_temperature_initial_layer` all match Native. `filament_self_index`
slices when variant expansion regenerates it; `print_extruder_id` slices when
printer variant columns do not materialize because `get_index_for_extruder` uses
`generated_extruder_id`; `adaptive_pressure_advance_overhangs` reads only when
adaptive PA and `enable_pressure_advance` are both true;
`filament_multitool_ramming_flow`/`volume` read only for a Type2 tower without
SEMM; `pressure_advance` reads only with pressure advance enabled. `[]` on
Floats/Percents vectors becomes `[0]` before slicing (`Config.hpp:937-940`),
so those keys follow Native's default-zero behavior; the variant arrays that
Native fills from the system preset (`nozzle_temperature`,
`nozzle_temperature_initial_layer`, `volumetric_speed_coefficients`,
`filament_wipe`, `filament_retract_when_changing_layer`, and the other
`filament_options_with_variant` keys) pad an empty destination with the source
front (`Config.hpp:698-715`, `OrcaSlicer.cpp:3690-3710`), matching Native's
220/`"0 0 0 0 0 0"`/`nil` values and the four-column export of
`filament_retract_when_changing_layer [""]` (all `nil`). The `238` validation
keys (`filament_diameter`, `nozzle_diameter`, `retraction_distances_when_cut`,
`travel_slope`) keep Native's range exit 238.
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

Each row records the upstream read site, the official Native 2.5.0 outcome for `[]` (`--debug 0 --slice 0 --outputdir out in.3mf`) on the parity fixtures, and the Ares verdict. `238` rows are validation exits, not typed refusals. Floats/percents `[]` reach deserialization as the empty wire and push `0` (`Config.hpp:937-940`), so they follow Native default-zero behavior. Variant arrays whose source preset is non-empty pad the empty destination with the source front (`Config.hpp:698-715`, `OrcaSlicer.cpp:3690-3710`). The duplicate scalar validation clone is removed from preset sanitization; one pass names the key and value in order and both normalizes numbers and decodes strings.

| key | upstream read | Native outcome for empty `[]` | Ares behavior |
| --- | --- | --- | --- |
| `adaptive_pressure_advance_overhangs` | GCode.cpp:9790 | Native prints (0) on ender3/two-region/two-categories (empty bools -> false) | Ares prints and matches Native (no refusal) |
| `deretraction_speed` | Extruder.cpp:237; GCodeProcessor.cpp:6417 | Native prints (0) on ender3/two-region/two-categories (empty floats -> [0]) | Ares prints and matches Native |
| `dont_slow_down_outer_wall` | CoolingBuffer.cpp:374 | Native prints (0) on ender3/two-region/two-categories | Ares prints and matches Native (no refusal) |
| `enable_pressure_advance` | GCode.cpp:4558,11480; AdaptivePAProcessor.cpp:54 | Native prints (0) on ender3/two-region/two-categories | Ares prints and matches Native (no refusal) |
| `extruder_offset` | GCode.cpp:11663; GCodeProcessor.cpp:3197 | Native prints (0) on ender3/two-region/two-categories | Ares prints and matches Native (no refusal) |
| `extruder_type` | PrintConfig.cpp:11649,11681; Print.cpp:4709 | Native crashes (-11) on ender3/two-region/two-categories (enum read in `PrintConfig.cpp:11649,11681`/`Print.cpp:4709`) | Ares refuses empty vector (exit 1) |
| `fan_max_speed` | CoolingBuffer.cpp:808 | Native prints (0) on ender3/two-region/two-categories (empty floats -> [0]) | Ares prints and matches Native |
| `fan_min_speed` | CoolingBuffer.cpp:769 | Native prints (0) on ender3/two-region/two-categories (empty floats -> [0]) | Ares prints and matches Native |
| `filament_cooling_moves` | WipeTower2.cpp:1168 | Native prints (0) on ender3/two-region/two-categories | Ares prints and matches Native (no refusal) |
| `filament_density` | GCodeProcessor.cpp:3209; Extruder.cpp:189 | Native prints (0) on ender3/two-region/two-categories (empty floats -> [0]) | Ares prints and matches Native |
| `filament_diameter` | GCodeProcessor.cpp:3207; Extruder.cpp:184 | Native exits 238 range validation (empty floats -> [0]) | Ares exits 238 with the same validation (no typed refusal) |
| `filament_end_gcode` | GCode.cpp:1186,4867 | Native prints (0) on ender3/two-region/two-categories | Ares prints and matches Native (no refusal) |
| `filament_is_support` | GCode.cpp:7085; ToolOrdering.cpp:1367,1397,1600,3376,3387,3438; WipeTower.cpp:2090; WipeTower2.cpp:1145 | Native prints (0) on ender3/two-region/two-categories/h2c, including `enable_support=1` on ender3 | Ares prints and matches Native (no refusal) |
| `filament_max_volumetric_speed` | GCode.cpp:762,9569,9647 | Native prints (0) on ender3/two-region/two-categories (empty floats -> [0], refreshed to 0) | Ares prints; config values match; two-categories retains the existing cooling fan M106 S51/S76 residual |
| `filament_minimal_purge_on_wipe_tower` | WipeTower2.cpp:1148; Print.cpp:5546,5553 | Native prints (0) on ender3/two-region/two-categories (empty floats -> [0]) | Ares prints and matches Native (no refusal) |
| `filament_multitool_ramming_flow` | WipeTower2.cpp:1209 | Native prints (0) on ender3/two-region/two-categories (empty floats -> [0]) | Ares prints and matches Native (no refusal) |
| `filament_multitool_ramming_volume` | WipeTower2.cpp:1208 | Native prints (0) on ender3/two-region/two-categories (empty floats -> [0]) | Ares prints and matches Native (no refusal) |
| `filament_ramming_parameters` | WipeTower2.cpp:1196 | Native reads a destroyed string into the Type1 tower size; the size depends on memory (this run: seeded differs, official equals; undefined) | Excluded from comparison |
| `filament_self_index` | ToolOrdering.cpp:1324; Print.cpp:4958-4968 | Native crashes (-11) on ender3/two-region when variant expansion does not run; prints (0) on two-categories/h2c where it regenerates | Ares refuses when raw is empty and printer variants do not materialize; prints and matches when variant expansion regenerates it |
| `filament_soluble` | GCode.cpp:6985,7050,7076,7080; ToolOrdering.cpp:3376,3387,3396,3434; WipeTower.cpp:2088; WipeTower2.cpp:1144 | Native prints (0) on ender3/two-region/two-categories/h2c, including `enable_support=1` on ender3 | Ares prints and matches Native (no refusal) |
| `filament_start_gcode` | GCode.cpp:4431,11018,11425 | Native prints (0) on ender3/two-region/two-categories | Ares prints and matches Native (no refusal) |
| `filament_tower_interface_print_temp` | WipeTower.cpp:2212; WipeTower2.cpp:1150; GCode.cpp:1386,1768,11278 | Native prints (0) on ender3/two-region/two-categories/h2c | Ares prints and matches Native (no refusal) |
| `filament_type` | GCodeProcessor.cpp:3161 | Native prints (0) on ender3; crashes (-11) on two-region/two-categories (single nozzle, two used filaments); h2c prints (0, default material PLA) | Ares prints and matches where Native prints (material lookup falls back to default `PLA`); refuses only for empty raw with single-nozzle multi-filament where `Print.cpp:1879` segfaults |
| `max_layer_height` | Slicing.cpp:49 | Native prints (0) on ender3/two-region/two-categories (empty floats -> [0]) | Ares prints and matches Native |
| `min_layer_height` | Slicing.cpp:40 | Native prints (0) on ender3/two-region/two-categories (empty floats -> [0]) | Ares prints and matches Native |
| `nozzle_diameter` | GCodeProcessor.cpp:3162; ToolOrdering.cpp:1512 | Native exits 238 range validation (empty floats -> [0]) | Ares exits 238 with the same validation (no typed refusal) |
| `nozzle_temperature` | GCodeProcessor.cpp:3202; GCode.cpp:530,1329 | Native prints (0) on ender3/two-categories/h2c; crashes (-11) on two-region (single nozzle, two used filaments) | Ares prints and matches where Native prints; refuses only for empty raw with single-nozzle multi-filament where `Print.cpp:1879-1882` segfaults |
| `nozzle_temperature_initial_layer` | GCodeProcessor.cpp:3201; GCode.cpp:531,1329 | Native prints (0) on ender3/two-region/two-categories/h2c | Ares prints and matches Native (no refusal) |
| `nozzle_temperature_range_high` | GCodeProcessor.cpp:3202; Print.cpp:1882; WipeTower2.cpp:1152 | Native prints (0) on ender3/two-categories/h2c; crashes (-11) on two-region (single nozzle, two used filaments) | Ares prints and matches where Native prints; refuses only for empty raw with single-nozzle multi-filament where `Print.cpp:1879-1882` segfaults |
| `nozzle_temperature_range_low` | Print.cpp:1881 | Native prints (0) on ender3/two-categories/h2c; crashes (-11) on two-region (single nozzle, two used filaments) | Ares prints and matches where Native prints; refuses only for empty raw with single-nozzle multi-filament where `Print.cpp:1879-1882` segfaults |
| `nozzle_volume_type` | PrintConfig.cpp:11650,11682; Print.cpp:4710 | Native crashes (-11) on ender3/two-region/two-categories (enum read in `PrintConfig.cpp:11650,11682`/`Print.cpp:4710`) | Ares refuses empty vector (exit 1) |
| `pressure_advance` | AdaptivePAProcessor.cpp:269; GCode.cpp:4560,11484 | Native prints (0) on ender3/two-region/two-categories (empty floats -> [0]) | Ares prints and matches Native (no refusal) |
| `print_extruder_id` | PrintConfig.cpp:10869,11604,12026; Print.cpp:4723; PrintApply.cpp:1627 | Native crashes (-11) on two-categories/h2c when printer variants materialize; prints (0) on ender3/two-region | Ares refuses when variants materialize; otherwise prints and matches Native |
| `retract_after_wipe` | Extruder.cpp:212; GCode.cpp:561 | Native prints (0) on ender3/two-region/two-categories (empty percents -> [0]) | Ares prints and matches Native |
| `retract_before_wipe` | Extruder.cpp:205; GCode.cpp:561 | Native prints (0) on ender3/two-region/two-categories (empty percents -> [0]) | Ares prints and matches Native |
| `retract_length_toolchange` | Extruder.cpp:248; GCode.cpp:1327,11124 | Native prints (0) on ender3/two-region/two-categories (empty floats -> [0]) | Ares prints and matches Native |
| `retract_lift_above` | GCodeWriter.cpp:911,944 | Native prints (0) on ender3/two-region/two-categories (empty floats -> [0]) | Ares prints and matches Native |
| `retract_lift_below` | GCodeWriter.cpp:912,945 | Native prints (0) on ender3/two-region/two-categories (empty floats -> [0]) | Ares prints and matches Native |
| `retract_restart_extra` | Extruder.cpp:243; GCodeProcessor.cpp:6416 | Native prints (0) on ender3/two-region/two-categories (empty floats -> [0]) | Ares prints and matches Native |
| `retract_restart_extra_toolchange` | Extruder.cpp:253 | Native prints (0) on ender3/two-region/two-categories (empty floats -> [0]) | Ares prints and matches Native |
| `retraction_distances_when_cut` | GCode.cpp:1585,3005,3776,11029,11417 | Native exits 238 range validation (empty floats -> [0]) | Ares exits 238 with the same validation (no typed refusal) |
| `retraction_length` | GCodeProcessor.cpp:6403; Extruder.cpp:217; GCode.cpp:1325,11123 | Native prints (0) on ender3/two-region/two-categories (empty floats -> [0]) | Ares prints and matches Native |
| `retraction_minimum_travel` | GCode.cpp:10533,10716 | Native prints (0) on ender3/two-region/two-categories (empty floats -> [0]) | Ares prints and matches Native |
| `retraction_speed` | GCodeProcessor.cpp:6404; Extruder.cpp:227; GCode.cpp:584 | Native prints (0) on ender3/two-region/two-categories (empty floats -> [0]) | Ares prints; config values match; two-categories retains the existing cooling fan M106 S51/S76 residual |
| `slow_down_for_layer_cooling` | CoolingBuffer.cpp:370 | Native prints (0) on ender3/two-region/two-categories | Ares prints and matches Native (no refusal) |
| `slow_down_layer_time` | CoolingBuffer.cpp:371 | Native prints (0) on ender3/two-region/two-categories (empty floats -> [0]) | Ares prints and matches Native |
| `slow_down_min_speed` | CoolingBuffer.cpp:372 | Native prints (0) on ender3/two-region/two-categories (empty floats -> [0]) | Ares prints and matches Native |
| `travel_slope` | Extruder.cpp:260; Print.cpp:1260 | Native exits 238 range validation (empty floats -> [0]) | Ares exits 238 with the same validation (no typed refusal) |
| `wipe_distance` | GCode.cpp:578,699; WipeTower2.cpp:1226 | Native prints (0) on ender3/two-region/two-categories (empty floats -> [0]) | Ares prints and matches Native |
| `z_hop` | GCodeWriter.cpp:914,947; Extruder.cpp:222; GCode.cpp:4689,10781 | Native prints (0) on ender3/two-region/two-categories (empty floats -> [0]) | Ares prints and matches Native |
| `long_retractions_when_cut` | GCode.cpp:1586,3004,3777,11030,11418 | Native crashes (-11) on two-categories/h2c when printer variants materialize; prints (0) on ender3/two-region | Ares refuses when variants materialize; otherwise prints and matches Native |
| `nozzle_flush_dataset` | OrcaSlicer.cpp:3953; PrintConfig.cpp:11955 | Native crashes (-11) on two-categories/h2c when printer variants materialize; prints (0) on ender3/two-region | Ares refuses when variants materialize; otherwise prints and matches Native |
| `nozzle_type` | GCodeProcessor.cpp:3189 | Native crashes (-11) on two-categories/h2c when printer variants materialize; prints (0) on ender3/two-region | Ares refuses when variants materialize; otherwise prints and matches Native |
| `retract_lift_enforce` | GCode.cpp:10866 | Native crashes (-11) on two-categories/h2c when printer variants materialize; prints (0) on ender3/two-region | Ares refuses when variants materialize; otherwise prints and matches Native |
| `retract_when_changing_layer` | GCode.cpp:7416,8200,8222,8466 | Native crashes (-11) on two-categories/h2c when printer variants materialize; prints (0) on ender3/two-region | Ares refuses when variants materialize; otherwise prints and matches Native |
| `wipe` | GCode.cpp:10846 | Native crashes (-11) on two-categories/h2c when printer variants materialize; prints (0) on ender3/two-region | Ares refuses when variants materialize; otherwise prints and matches Native |
| `z_hop_types` | GCode.cpp:1209,1734,6726,8467 | Native crashes (-11) on two-categories/h2c when printer variants materialize; prints (0) on ender3/two-region | Ares refuses when variants materialize; otherwise prints and matches Native |
| `filament_wipe` | GCode.cpp:8767,8930; Config.hpp:676-682 | Native prints (0) on ender3/two-region/two-categories; variant refresh fills empty column from source front | Ares prints and matches; all variants `nil` for `[]` or `[""]` |
| `filament_retract_when_changing_layer` | GCode.cpp:7416,8200,8222,8466; Config.hpp:676-682 | Native prints (0) on ender3/two-region/two-categories; variant refresh fills empty column from source front | Ares prints and matches; `--export-3mf` on two-categories writes four `nil` columns for `[""]` |
| `volumetric_speed_coefficients` | GCode.cpp:9572; Config.hpp:676-682 | Native prints (0) on ender3/two-region/two-categories; variant refresh fills empty column from source front | Ares prints and matches all four `0 0 0 0 0 0` values on two-categories |

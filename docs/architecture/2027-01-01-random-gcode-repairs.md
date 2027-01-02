# Random real-printer G-code repairs (TODO 846)

Repairs for the four remaining differences of TODO 841 after the resource-folder
rerun. W42 repairs 284/487 (seam spline), 401/446 (automatic brim) and 591
(belt fan-off ordering).

## Repairs of TODO 844

Reduced W43 cases cover the seam spline assert and Householder empty-tail step, the automatic-brim thermal length table, and the belt fan-off before a `force_no_extrusion` wipe (`GCode.cpp:10131`).

The belt fixture variants `seam_slope_type = external`, `zaa_enabled = 1` and both together each show 0 differing G-code lines against the original, so no extra contour/scarf belt mark test is needed.

## a) Bare vector placeholders (`{pressure_advance}`)

Rule from the original:

- `PlaceholderParser.cpp:1315-1320`: for a bare (non-indexed) vector option,
  `per_filament` is true only when `"filament_" + opt_key` is in
  `filament_extruder_override_keys` (`PrintConfig.cpp:97-122`); the element
  index is `per_filament ? current_extruder_id : get_extruder_id()`.
- `PlaceholderParser.cpp:948-962`: `get_extruder_id()` returns
  `filament_map[current_extruder_id] - 1` when the 1-based map entry is
  positive, otherwise it returns `current_extruder_id`.
- `GCode.cpp:10972-11014` remaps variant-indexed filament arrays to filament
  order and installs `filament_map`; `GCode.cpp:11084-11099` renders
  `filament_start_gcode` with the new filament id.

Therefore the bare-vector placeholders indexed by the current filament id are
the 19 override keys: `retraction_length`, `z_hop`, `z_hop_types`,
`retract_lift_above`, `retract_lift_below`, `retract_lift_enforce`,
`retraction_speed`, `deretraction_speed`, `retract_restart_extra`,
`retraction_minimum_travel`, `retract_length_toolchange`,
`retract_restart_extra_toolchange`, `wipe_distance`,
`retract_when_changing_layer`, `wipe`, `retract_before_wipe`,
`retract_after_wipe`, `long_retractions_when_cut`,
`retraction_distances_when_cut`. Every other per-variant filament vector
(`filament_max_volumetric_speed`, `filament_pre_cooling_temperature`,
`filament_pre_cooling_temperature_nc`, `filament_cooling_before_tower`,
`nozzle_temperature_initial_layer`, `nozzle_temperature`,
`first_layer_temperature`, `pressure_advance`, `enable_pressure_advance`,
`fan_min_speed`, `fan_max_speed`, `additional_cooling_fan_speed`,
`filament_minimal_purge_on_wipe_tower`, `filament_multitool_ramming`,
`filament_multitool_ramming_volume`, `filament_multitool_ramming_flow`,
`nozzle_temperature_range_low`, `nozzle_temperature_range_high`,
`flush_volumetric_speeds`, `flush_temperatures`) uses the mapped extruder id.

Ares chose the index in `expression/parser/variable.rs`; it used the current
filament id for every bare vector. The fix checks the override list at that one
place and otherwise reads `filament_map` (falling back to the current filament
id for a missing/non-positive entry). The test fixture is a 15 KB two-filament
project; red line: `line 1890 expected ";PA=0.015"; actual ";PA=0"`.

## b) Layer time parser and non-finite fan time

Original `CoolingBuffer.cpp:395-436` only stops on `;` when it starts a word;
its word skipper stops on space/tab/NUL, so for
`G1 x-12 Y-13 F4000; Filament gcode` it parses `F` from `Filament` with value
0 and sets feedrate 0. The move has nonzero length, so
`line.time = line.length / 0` is `inf`, and `layer_time` becomes `inf`.
Ares stopped at `;` and kept finite layer time: for TODO 841 case 321 Ares
printed `layer_time=29.32777786254882812` (layer 5) and
`layer_time=27.80889129638671875` (layer 43), while the original's layer time
is `inf`. The original `CoolingBuffer.cpp:816-821` then skips both
interpolation comparisons and keeps the initial `fan_min_speed` (10%, `M106
S25`). Ares also treated a non-finite runtime time as absent and fell back to
`base_speed_for_layer`, which returned `fan_max_speed` (100%, `M106 S255`).

The fix makes `parse_position_line` follow the original word/comment loop and
keeps the runtime baseline when `layer_time` is non-finite. The 15 KB fixture
red line was `line 1641 expected "M106 S25"; actual "; CHANGE_LAYER"`; after
the parser fix but before the non-finite fan fix it was `expected "M106 S25";
actual "M106 S255"`. Both official and seeded lanes are green.

## c) ZAA curled-perimeter estimation order

Original `Print.cpp:3538` calls `obj->estimate_curled_extrusions()` before
`Print.cpp:3584` runs `obj->contour_z()`. Curled perimeters are therefore
measured on the raw perimeter polylines. Ares ran `curl_estimation::estimate`
after `contour_z::prepare` and after island ordering, so on a ZAA project it
measured the contoured paths instead.

In TODO 841 case 590, layer 117's outer wall has 18 raw vertices; Z
contouring adds 6 points on the straight spans. The 3/9/16 mm curvature walk
(`ExtrusionProcessor.hpp:374-431`) sees `0.353967` on the raw vertex pair but
`0.29471052` on the contoured sequence. The chained curled height
(`SupportSpotsGenerator.cpp:98-130`) becomes `0.351061` instead of
`0.16991772`, and the artificial curl distance in the overhang overlap
(`ExtrusionProcessor.hpp:375-420`) becomes about twice as large. On layer 118
processed point 13 the overlap is `0.43693` in the original but `0.52037` in
Ares, crossing the 50% overhang fan threshold. The original therefore takes
the segmented branch with quantized lengths, while Ares emitted the constant
branch with unrounded lengths.

The fix computes the curled lines from `PreparedPostFillEntities` before
`contour_z::prepare` and installs them on the ordered layers later. The frozen
fixture `tests/parity/todo846-curl-before-contour/project.3mf` red line was
`line 172405 expected "G1 X96.128 Y133.125 E.00302"; actual "G1 X96.128 Y133.125
E.00304"`. Both official and seeded lanes are green, as are the parity runner's
`zaa` and `contour` filters. Cases 52, 321 and 590 from TODO 841 match; cases
401 and 446 (no ZAA) produce byte-identical output to the base Ares.

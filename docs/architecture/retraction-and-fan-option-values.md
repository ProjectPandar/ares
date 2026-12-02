# Retraction and part-fan option contrasts

These tests cover existing behavior; they do not change runtime configuration,
geometry, motion emission or the comparator. Compare the entire G-code stream
from the validated project-slice API and `ares slice` against OrcaSlicer v2.5.0
(`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). Paired runs use the official
and seeded references. The Native stream must demonstrate the intended option
change outside the configuration footer, in addition to matching both Ares
outputs for each control and non-default input.

| Upstream owner (`src/libslic3r/`) | Existing Ares destination (`crates/ares-core/src/`) | Public contrast |
| --- | --- | --- |
| `Extruder.cpp:203–213`; `GCode.cpp:538–597,10837–10862` (wipe retraction budget and final top-up); `Print.cpp:4736–4754,4863–4881` (nullable override) | `options/project_config_views/retract.rs` and `project_slice/gcode_emit/motion/travel/wipe_sequence.rs` | Ender-3 cube, 2 mm retract with 20% before wipe. Change `retract_after_wipe` from `0%` to `55%`, or leave the machine value unchanged and set `filament_retract_after_wipe` from `nil` to `35%`. Keep the wipe path and total retract unchanged; observe less negative E while wiping and the reserved 1.1 or 0.7 mm E-only tail. |
| `GCode.cpp:8779–8827,8929–8940` and `WipePathHelpers.cpp` (inward path offset) | `project_slice/gcode_emit/motion/loop_paths/wipe_inward/emit.rs` | Ender-3 three-wall synthetic slab, with inward wipe enabled and a preceding inner wall. Change `wipe_inward_distance` from `50%` to `80%`; the inward negative-E travel moves farther from the outer boundary. |
| `PrintConfig.cpp:12356–12384` (merge); `Extruder.cpp:246–249`; `GCodeWriter.cpp:1468–1476`; `GCode.cpp:11124,11173,11256–11257` (toolchange lengths, including the stock template) | `options/project_config_views/retract.rs`, `project_slice/gcode_emit/motion/travel/wipe_sequence.rs` and `project_slice/gcode_emit/tool_transition/change/dynamic/mod.rs` | Stock Prusa XL 5T with two stock PLA filaments assigned to two cubes and no tower. Override `filament_retract_length_toolchange` from inherited 10 mm on both tools to 3.5 and 4.25 mm. Observe those values in the stock tool-pick/reload flow for the corresponding tools, not just in the footer. |
| `GCode/CoolingBuffer.cpp:773–842` (closed first layers, hard override, ordinary and anchored ramp) | `project_slice/gcode_emit/cooling/initialize.rs` and `options/part_cooling_fan.rs` | Extend the stock Ender-3 cube fan test. At normal 80% fan: change `close_fan_the_first_x_layers` from 1 to 2; with closed layers held at 0, change `initial_layer_fan_speed` from -1 to 40 and `full_fan_speed_layer` from 0 to 4 independently. Preserve the existing anchored, explicit-off and closed-layer precedence cases. Observe modal part-fan PWM during positive-E model moves, not startup or auxiliary fan commands. |

Use the existing project and G-code observer seams under `orca_parity`. Freeze
input-only synthetic projects for the wipe and toolchange contrasts (mesh and
other project options remain unchanged within each pair). The fan test exports
a synthetic cube with stock machine/process/filament presets and controlled
fan values. Do not store reference G-code with the fixtures.

Out of scope: `filament_retract_restart_extra_toolchange` without an automatic
E-motion contrast, `deretract_speed_extruder_change` (not used by the Native
slicer), high-precision formatting, and mass-aware Y acceleration.

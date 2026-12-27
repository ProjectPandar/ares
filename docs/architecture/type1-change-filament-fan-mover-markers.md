# Type-1 change-filament fan-mover skip markers

## Upstream boundary

Port `OrcaSlicer/src/libslic3r/GCode.cpp`:

- `:1095-1100`: `wrap_custom_gcode_for_fan_mover` returns the G-code unchanged when `fan_speedup_time == 0 && fan_kickstart <= 0`; otherwise it brackets the string with `"_FAN_MOVER_SKIP_START\n"` and `"_FAN_MOVER_SKIP_END\n"`.
- `:1475-1481`: the Type-1 wipe-tower `append_tcr` path wraps the rendered `change_filament_gcode` immediately after placeholder processing, then appends `"_FORCE_RESUME_FAN_SPEED\n"`, toolchange command and travel after the end marker.
- `:11358-11364`: the non-tower `set_extruder` path uses the same wrapper around the parsed change G-code before `"_FORCE_RESUME_FAN_SPEED\n"`.

`FanMover.cpp:453-469,524` consumes these markers and drops them from output; while inside them it flushes fan commands instead of reordering an `M106` inside a custom toolchange sequence.

## Ares destination boundary

`crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/emit.rs` renders `change_filament_gcode` (`templates::render`) and appends `_FORCE_RESUME_FAN_SPEED`, toolchange command and travel without the skip brackets. Bracket only the rendered change-filament string with the same gate used by `tool_transition/change.rs:95-102`, before appending `_FORCE_RESUME_FAN_SPEED` and subsequent motion. The FanMover consumer (`fan_mover.rs:130-152`) already handles the markers.

## Included and deferred

Included: Bambu/AMS Type-1 wipe-tower change-filament blocks with `fan_kickstart > 0` or `fan_speedup_time != 0`, including `M106 P1 S255` edited/followed by `M106 P[0] S0`, H2C/A1 printers, non-Bambu tool-changers using Type-1 towers, and the disabled gate (no markers).

Deferred: FanMover's delay/kickstart buffering algorithm itself and the non-Type-1 toolchange path, which already emits the markers.

# FanMover Wraps Both Custom Change-Filament Entry Points

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:1095-1100`:
  `wrap_custom_gcode_for_fan_mover(config, gcode)` returns `gcode` unchanged when
  `fan_speedup_time == 0 && fan_kickstart <= 0`, otherwise returns
  `";_FAN_MOVER_SKIP_START\n" + gcode + ";_FAN_MOVER_SKIP_END\n"`.
- `GCode.cpp:11354-11372` (`set_extruder`): renders `change_filament_gcode`,
  `check_add_eol`, wraps it with the fan-mover markers, adds another EOL, appends
  `;_FORCE_RESUME_FAN_SPEED\n`, then `get_last_z_from_gcode` runs on that wrapped and
  resumed text.
- `GCode.cpp:1473-1489` (Type1 wipe tower `append_tcr`): the same order wraps the
  rendered `change_filament_gcode` a second time for every Bambu printer; Ares was
  missing this second wrap, so FanMover split `M106 P1 S255 / M400 S3 / G1 X70 F5000`
  in the tower toolchange.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit.rs`: one shared
  `wrap_custom_gcode_for_fan_mover(settings, gcode)` helper implementing the upstream
  config gate and marker wrapping.
- `crates/ares-core/src/project_slice/gcode_emit/tool_transition/change.rs`: use the
  shared helper, keep the post-wrap resume marker, and read the last motion Z from the
  wrapped emitted text.
- `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/emit.rs`: after
  `templates::render` (which already adds EOL), wrap with the same helper before
  appending `;_FORCE_RESUME_FAN_SPEED\n` and reading Z from the wrapped text.

## Included and Deferred Behavior

- **Included**: `bbl-type1-tower/enabled` and `bbl-type1-tower/pla-caps-on` with
  `fan_kickstart=0.3` match Native byte-for-byte, including `M106 P1 S255`, `M400 S3`
  and `G1 X70 F5000`; `fan_speedup_time=0.5` and rate-smoothing controls stay equal.
- **Deferred**: no change to FanMover's internal buffering/time model or other custom
  G-code hooks.

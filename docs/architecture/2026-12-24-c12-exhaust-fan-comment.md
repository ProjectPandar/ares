# C12: exhaust fan command includes the gcode_comments suffix

## OrcaSlicer boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/GCodeWriter.cpp:1614-1628`:

- `GCodeWriter::set_exhaust_fan(speed)` writes `M106 P3 S<speed/100*255>`.
- When `GCodeWriter::full_gcode_comment` is set (configured from
  `print->config().gcode_comments` at `GCode.cpp:2860`), it appends
  ` ; disable exhaust fan ` for speed 0 or ` ; enable exhaust fan ` otherwise,
  including the trailing space, before the newline.

Included: the comment suffix on the print-start and print-end exhaust fan
commands when `gcode_comments` is enabled. Deferred: fan speed selection,
unchanged.

## Rust boundary

- `crates/ares-core/src/project_slice/gcode_emit/machine/exhaust_fan.rs`
  `append_speed` always wrote `M106 P3 S{pwm}\n` without the optional
  comment, ignoring `gcode_comments`.
- Read the effective `gcode_comments` option from the traversal in
  `append_print_start`/`append_print_end` and append the upstream suffix with
  its trailing space when enabled.

## Verification

New Native-backed parity case in
`crates/ares-cli/tests/orca_parity/sweep_parity/c12_exhaust_fan_comment.rs`
slices the tracked `tests/parity/cube10.stl` with the stock BBL X1 Carbon 0.4
nozzle profile, `gcode_comments=1` and filament `activate_air_filtration=1` in
both lanes and compares complete G-code and reports against Native. Before this
change the exhaust-fan comment suffix is missing.

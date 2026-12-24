# S519: zero-length support interface uses the small-support speed

## OrcaSlicer boundary

- `src/libslic3r/GCode.cpp:9018-9036`: `speed_for_path` applies the
  small-support-perimeter speed whenever `length <= SMALL_PERIMETER_LENGTH(...)`.
  A zero threshold leaves zero-length entities eligible (`0 > 0` is false).
- `src/libslic3r/GCode/AvoidCrossingPerimeters.cpp:514-529`: support layers
  use the default nozzle-diameter spacing when no object layer is attached.

## Rust boundary

- `gcode_emit/motion/support.rs`: `ShortPathSpeeds::select` only rejects a
  path when `length() > length_limit`.

Verification: `sweep_parity/s519_support_zero_length_speed.rs` compares the
full G-code and report for `extruder_idler.obj` with support enabled and
`support_top_z_distance=0` (no `reduce_crossing_wall`) against Native; the
old early return differs on the zero-length support interface path and the
new output is fully equal.

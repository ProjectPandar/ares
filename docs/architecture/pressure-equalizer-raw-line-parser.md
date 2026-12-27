# PressureEqualizer Raw Line and Number Parsing

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode/PressureEqualizer.cpp:102-135` (`process_layer`):
  splits the layer at `\n` only, keeps any `\r` byte in the raw line, and feeds every
  non-empty line into `process_line` until the terminating NUL; a final newline does not
  create an extra empty line.
- `OrcaSlicer/src/libslic3r/GCode/PressureEqualizer.cpp:214-263` (`parse_int`,
  `parse_float`, `string_to_float_decimal_point`): `parse_int` uses `strtol` and throws
  `InvalidArgument` when the terminator is not whitespace/EOL; `case 'G'` catches it,
  calls `eatws`, and keeps the line as `OTHER` instead of dropping it. `parse_float`
  calls `fast_float::from_chars` at the current byte: it skips no leading whitespace,
  does not accept a leading `+`, accepts `inf`/`nan`, and throws
  `Slic3r::RuntimeError("PressureEqualizer: Error parsing a float")` when the parsed
  span is empty or the next byte is not whitespace/EOL.
- `PressureEqualizer.cpp:340-430` (`case 0/1`, `case 92`): `G0`/`G1` parses each axis
  value with `parse_float`; `G92` sets an axis to 0 when the next byte is whitespace or
  EOL, otherwise parses with `parse_float`. The loop advances over bytes, so UTF-8
  bytes after a valid line never split a Rust `str` boundary.
- `PressureEqualizer.cpp:635`: the deceleration interpolation
  `pos_start[4] + (pos_end_bak[4] - pos_start[4]) * (float(i) - 0.5f) / float(nSegments)`
  uses only `float` operands and stays `f32`. Only the acceleration loop is `double`
  because `target_max_feedrate` is `double`.
- `PressureEqualizer.cpp:154-158`: the 128-line lookback streams raw lines; a parse error
  propagates out of `process_layer` as a slicing exception and stops G-code export.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/pressure_equalizer/pass.rs`: split layers on
  `\n` while retaining `\r`; make `process_layer_lines`, `process_layer` and `flush`
  return a `Result` carrying the parser error into the G-code export pipeline.
- `crates/ares-core/src/project_slice/gcode_emit/pipeline.rs` and `cooling.rs`: a Stage 2
  error is held and returned through the normal `SliceError::Slicing` failure path
  (CLI return code -100 / 156), including threaded and inline pipelines.
- `crates/ares-core/src/project_slice/pressure_equalizer/line.rs`,
  `line/commands.rs` and `line/lex.rs`: byte-oriented `G0/G1/G92` axis parsing,
  `fast_float`-compatible number scan, and invalid `G` command lines retained as `OTHER`.
- `crates/ares-core/src/project_slice/pressure_equalizer/emitter/split.rs`: decel
  interpolation back to `f32`; accel interpolation remains `f64`.

## Output Formatting and Defined Extensions

- `emitter.rs::format_axis` formats `GCodeFormatter::emit_axis` (`GCodeWriter.hpp`):
  the value is scaled and rounded to an integer first, so any value that rounds to
  zero emits `0` and never `-0` (central-origin printers hit this on axis endpoints).
- A custom tool line that selects a non-existent filament (for example `T9` or
  `T-1`) has no valid cross-section in the upstream port; upstream reads past its
  filament table. Ares defines that cross-section as `0`, passing the affected lines
  through without smoothing and without panic or refusal.
- The volumetric correction comment and time-minute helper comment describe only
  the behavior implemented: no upper clamp in release builds, and non-finite time
  values (including NaN) mapped to `i32::MIN`.

## Included and Deferred Behavior

- **Included**: the `lines.sh` witness matrix (invalid G codes, CRLF, float errors,
  `G92` blank/end/bad values, UTF-8 bytes, `inf`, lower-case G codes, T lines and
  before-layer custom G-code) matches Native CLI status, stderr/report and G-code.
- **Deferred**: no change to pressure-rate equations or M73 time estimation; the `inf`
  witness may retain only the M73 time-value difference caused by inf feedrate handling.

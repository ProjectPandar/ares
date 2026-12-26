# CoolingBuffer Feedrate Integer Prefix Parsing (`atoi`)

## Upstream Source Boundary

- **File:** `OrcaSlicer/src/libslic3r/GCode/CoolingBuffer.cpp`
- **Functions / Lines:**
  - `CoolingBuffer::parse_layer_gcode` (`CoolingBuffer.cpp:408-412`): parses `F` words on `G0`/`G1`/`G2`/`G3` lines with `atof_decimal_point` and sets `CoolingLine::TYPE_HAS_F`.
  - `CoolingBuffer::apply_layer_cooldown` (`CoolingBuffer.cpp:985-1005`): locates `" F"` on non-slowed lines with `TYPE_HAS_F` and parses the modal feedrate integer via `atoi(fpos)` (`CoolingBuffer.cpp:995`) to compare against `current_feedrate` for duplicate `F` stripping (`CoolingBuffer.cpp:996-1003`).

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/cooling/feedrate/rewrite.rs` (`parse_integer`)

## Included Behavior

1. Replace the panicking `str::parse::<i32>().expect(...)` call in `parse_integer` with C `atoi`-compatible ASCII prefix parsing matching `CoolingBuffer.cpp:995`:
   - Skip leading ASCII whitespace, consume at most one leading `+` or `-`, then accumulate leading ASCII digits.
   - Return `0` when no ASCII digits follow (e.g. fractional-without-leading-zero words such as `F.5`, `F-.5`, `F+.5`, or non-finite words such as `FNaN`, `FInf`, `F-Inf`).
   - Saturate the 64-bit signed accumulator at `i64::MAX` / `i64::MIN` before narrowing to `i32`, matching glibc `atoi` (`(int)strtol(s, NULL, 10)`) without panicking on `i32` overflow (e.g. `F99999999999`, `F-99999999999`).

## Non-Emulated Upstream Undefined Behavior

- Non-finite feedrate tokens (`FNaN`, `FInf`, `F-Inf`) no longer panic in `CoolingBuffer` rewriting; Ares completes cleanly with finite clamped feedrates and finite `M73` / estimated time headers rather than emulating upstream's x86 float-to-int `INT_MIN` (`M73 P-2147483648`) / `nans` output.

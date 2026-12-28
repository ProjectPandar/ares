# Processor Float `%g` Scientific Notation (`std::ostringstream` Precision 6)

## Upstream owner and Rust destination

This is a source-cited `libslic3r` `GCode` formatting rewrite slice, not an Ares-owned formatting policy.

- `OrcaSlicer/src/libslic3r/GCode.cpp:11490-11502` (`polygon_to_string`) and `OrcaSlicer/src/libslic3r/GCode.cpp:11552-11553` (`GCode::set_object_info`) serialize `EXCLUDE_OBJECT_DEFINE` `CENTER` and `POLYGON` coordinates by streaming `double` values into a default-configured `std::ostringstream` (C locale, precision 6, default `%g` notation).
- `OrcaSlicer/src/libslic3r/GCode/GCodeProcessor.cpp` and `OrcaSlicer/src/libslic3r/GCode/WipeTower2.cpp` likewise stream tag widths/heights, wipe-tower coordinates, and adaptive pressure-advance flow values via default `std::ostringstream` (`%.6g` formatting).

Exact Rust destination:
- `crates/ares-core/src/project_slice/gcode_emit/emit_helpers.rs:133-158` (`format_processor_float` and `push_processor_float`), which serves `footprint.rs`, `tags.rs`, `wipe_tower/*`, and `motion/path/adaptive_pa.rs`.

## Defect and scope

`push_processor_float` computed `magnitude = value.abs().log10().floor() as i32` and always emitted fixed-point decimals with `precision = (5 - magnitude).max(0)`. Under default `std::ostringstream` (`%.6g`), any value whose post-rounding base-10 exponent `exp` satisfies `exp < -4` or `exp >= 6` switches to scientific notation with trimmed trailing zeros and at least two exponent digits (for example, `3.70605e-07`, `-6e-06`, `1e+06`). On Delta printers centered at `(0, 0)` such as FLSun V400, near-zero object centers and convex-hull polygon vertices fall below `1e-4` and diverged (`0.000000370605` vs `3.70605e-07`, `-0.000006` vs `-6e-06`).

- **Included:** Format finite non-zero values in `push_processor_float` using post-rounding 6-significant-digit `%g` semantics: fixed-point for `-4 <= exp <= 5` and scientific notation (`e±dd`) for `exp < -4 || exp >= 6`, with trailing zeros and trailing decimal point stripped and post-rounding exponent carry handled (for example, `9.999999e-5` rounds to `1e-4` and formats as `0.0001`).
- **Deferred / out of scope:** Fixed-precision motion word formatting (`X`/`Y`/`Z`/`E`/`F`) in `GCodeWriter` (`xy_words` / `write_decimal`) is unchanged.

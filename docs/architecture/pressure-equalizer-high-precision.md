# PressureEqualizer high precision extrusion emission

OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` stores the
export precision on the pressure equalizer
(`src/libslic3r/GCode/PressureEqualizer.cpp:44-46`,
`PressureEqualizer.hpp:88`) and uses it when an equalized line is emitted
through `push_line_to_output` (`PressureEqualizer.cpp:930-967`).

## Upstream boundary

- `push_line_to_output` clamps and quantizes the feedrate (`:932-936`) and
  keeps the feedrate line at three decimals:
  `GCodeG1Formatter feedrate_formatter(high_precision); emit_f` (`:950-952`,
  `GCodeWriter.hpp:406-417`) uses `GCodeFormatter::F_EXPORT_DIGITS = 3`
  (`GCodeWriter.hpp:336,366-368`).
- The emitted extrusion line uses `GCodeFormatter::xyz_digits(high_precision)`
  for provided X/Y/Z (`PressureEqualizer.cpp:958-960`) and
  `GCodeFormatter::e_digits(high_precision)` for E (`:961`);
  `GCodeWriter.hpp:334-335` returns 4/3 and 6/5.
- A line uses high precision only when `m_high_precision &&
  !is_support(line.extrusion_role)` (`PressureEqualizer.cpp:948-949`).
  `is_support` covers SupportMaterial, SupportMaterialInterface and
  SupportTransition (`ExtrusionEntity.hpp:113-118`).
- Markers and comment emission (`PressureEqualizer.cpp:953-954,963-964`),
  split geometry and slope limiting are unchanged; only the formatted
  extrusion line changes.

## Ares destination

- `crates/ares-core/src/project_slice/pressure_equalizer/pass.rs`: add
  `high_precision` to `PressureEqualizerPass`, take it in `new`, and pass it
  through `emit`/`output_gcode_line`.
- `crates/ares-core/src/project_slice/pressure_equalizer/emitter.rs`:
  `push_line_to_output` computes `high_precision && !is_support(role)` and
  selects xyz/e digits for the extrusion line while keeping the feedrate line
  at three decimals.
- `crates/ares-core/src/project_slice/pressure_equalizer/emitter/split.rs`:
  carry `high_precision` in `SplitParameters` to every emitted segment.
- `crates/ares-core/src/project_slice/gcode_emit/cooling/initialize.rs`:
  pass the effective `high_precision_gcode` setting into
  `PressureEqualizerPass::new`.

## Included and deferred

- **Included:** role-aware high precision formatting of equalizer-emitted
  extrusion G1 lines, including split segments; support roles keep standard
  precision; feedrate F keeps three decimals.
- **Deferred:** the decimal-F modal deduplication owned by another slice
  (`pressure_equalizer_fractional_feedrate.rs`) is not changed; no
  pressure-equalizer limiting, parser or layer ordering behavior is altered.

## Public parity cases

The committed fixture `tests/parity/pressure-equalizer-high-precision/pe-high-precision.3mf`
(sha256 `5ab5bf12d0d860d84728b6715484e2bb9b4a0202efb850e8160680e6182b4094`)
derives from `tests/parity/high-precision-gcode/stock-precision.3mf`
(`high_precision_gcode=1`, relative E) and changes only
`max_volumetric_extrusion_rate_slope` to `0.5`; the stock segment length is
already `3` and external-perimeter-only smoothing is `0`.

Observed before the port with the fixture: Native emits
`G1 X103.8833 Y102.6902 E.027919` while Ares emits
`G1 X103.883 Y102.69 E.02792` (2216 diff lines in the normalized G-code).
The stock-precision baseline without the slope option compares equal. Run the
committed case in both the official and seeded lanes.

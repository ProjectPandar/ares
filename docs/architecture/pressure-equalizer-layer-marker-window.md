# PressureEqualizer Line Stream Must Exclude the Internal Part-Fan Marker

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode/PressureEqualizer.cpp:102-200` (`process_layer`):
  - Stores every input line (including comments and cooling markers) in `m_gcode_lines` and walks
    128-line sliding windows (`max_look_back_limit`, `:36`, `:154-158`) over the previous and current layer.
  - `advance_segment_beyond_small_gap` (`:164-184`) accumulates the XY distance of non-extruding lines
    in `double` from the narrowed `GCodeLine::dist_xy()` float.
  - The upstream `GCode` layer text has no equivalent of Ares’s internal `;__ARES_PART_FAN_STATE__`
    line, so those lines must not occupy a `m_gcode_lines` slot.
- Upstream `PressureEqualizer.cpp` includes both `<cmath>` and `<math.h>`; the global `sqrt` overloads
  therefore return `float` for float arguments, matching Ares’s existing `f32` square roots.
- Exact upstream scalar rules kept by the port: slope scaling is `float(slope) * 60.f * 60.f`
  (`:74-75`), feedrate quantization is `std::round(new_feedrate / 60.0) * 60.0` in `double` then
  assigned to `float` (`:936`), `volumetric_correction_avg` has only the lower `0.05f` clamp
  (`PressureEqualizer.hpp:139-145`), accel/decel feedrate interpolation is evaluated in `double`
  before narrowing (`:608,635`), and `distance_traveled` is `double` (`:168`).

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/pressure_equalizer/pass.rs`:
  - `PressureEqualizerPass::process_layer` strips a leading internal `PART_FAN_MARKER` before feeding
    lines to the upstream line stream. The held-back layer’s marker is kept in `pending_prefix` and
    prepended to the emitted layer string, so the CoolingBuffer still receives it in the same place.
  - `flush` prepends the final held-back prefix after emitting the final layer.
- The scalar rules above are implemented across `pass.rs`, `limiter.rs`, `line.rs`,
  `line/commands.rs`, `emitter.rs` and `emitter/split.rs`; this fix aligns the remaining
  feedrate quantization, interpolation, volumetric-correction and gap-distance sites.

## Included and Deferred Behavior

- **Included**: Layer G-code is byte-identical to Native for the curved `pe-high-precision.3mf`
  geometry with `max_volumetric_extrusion_rate_slope=0.5`; the internal fan marker still reaches
  CoolingBuffer unchanged.
- **Deferred**: No change to M73 time estimation, cooling slowdown, or marker stripping in later
  GCodeProcessor stages.

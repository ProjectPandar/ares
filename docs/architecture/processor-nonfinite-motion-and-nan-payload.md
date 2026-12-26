# GCodeProcessor Non-Finite Motion Early Return and `nan(payload)` Parsing

## Upstream Source Boundary

- **Files:**
  - `OrcaSlicer/src/libslic3r/GCodeReader.cpp:94`: parses numeric axis words via `fast_float::from_chars`, which accepts IEEE `nan(char-seq)` payloads (matching Pass-2 `export_lines/reader/number.rs:8-19`).
  - `OrcaSlicer/src/libslic3r/GCode/CoolingBuffer.cpp:408,488`: parses axis words with `atof_decimal_point` (which accepts `nan(char-seq)`) and assigns extruder-only length only under `else if (std::abs(dif[3]) > 0.f)`, leaving `line.length = 0.0f` when `dif[3]` is `NaN`.
  - `OrcaSlicer/src/libslic3r/GCode/GCodeProcessor.cpp:5277-5295`: `GCodeProcessor::process_G1` updates `m_end_position`, computes `delta_pos`, accumulates `max_abs_delta = std::max<float>(max_abs_delta, std::abs(delta_pos[a]))`, and returns early when `max_abs_delta == 0.0f` before pushing any `TimeMachine` block or `MoveVertex`.
  - `OrcaSlicer/src/libslic3r/GCode/GCodeProcessor.cpp:5567,7811-7835,7921,7948-7955`: when Marlin 2 junction deviation yields `NaN` (e.g. `jd_unit_vec` with `delta_pos[E] = NaN`), `std::max(NaN, -0.999999f)` remains `NaN`, `use_junction_deviation = (vmax_junction_jd >= 0.0f)` evaluates `false`, and classic jerk fallback reads `get_axis_max_jerk_with_jd` (`sqrt(jd * effective_acc * 2.5)`).

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/emit_helpers.rs` (`parse_f64_slow`)
- `crates/ares-core/src/project_slice/gcode_emit/cooling/feedrate/parse.rs` (`measure_movement`)
- `crates/ares-core/src/project_slice/gcode_emit/processor/motion_util.rs` (`parse_numeric_word_bytes`, `has_unknown_axis`)
- `crates/ares-core/src/project_slice/gcode_emit/processor/motion/parse.rs` (`linear_motion`, `finish_motion_block`)
- `crates/ares-core/src/project_slice/gcode_emit/processor/motion/segment.rs` (`segment_block`)
- `crates/ares-core/src/project_slice/gcode_emit/processor/motion/planner/junction.rs` (`junction_deviation_speed`)
- `crates/ares-core/src/project_slice/gcode_emit/processor/motion/planner/mod.rs` (`prepare`)

## Included Behavior

1. **Unified `nan(payload)` parsing (`GCodeReader.cpp:94`, `CoolingBuffer.cpp:408`):** Recognize signed/unsigned `nan(char-seq)` payloads in `emit_helpers::parse_f64_slow` so both `CoolingBuffer` and Pass-1 `GCodeProcessor` match upstream and Pass-2 `export_lines/reader/number.rs:8-19`.
2. **`CoolingBuffer` non-finite E-delta length (`CoolingBuffer.cpp:488`):** Guard extruder-only length assignment with `abs(dif[3]) > 0.0` so a `NaN` E-delta leaves `line.length = 0.0` rather than `NaN`.
3. **`max_abs_delta == 0.0f` early return (`GCodeProcessor.cpp:5287-5295`):** Accumulate `max_abs_delta` using C++ `std::max<float>` ordering (`abs > max_abs_delta`), returning `None` when `max_abs_delta == 0.0f`, and guard `distance.is_nan() || distance <= f64::EPSILON` in `finish_motion_block` and `segment_block`.
4. **Marlin 2 JD `NaN` fallback (`GCodeProcessor.cpp:5567,7811-7835,7921,7948-7955`):** Return `None` from `junction_deviation_speed` when `junction_cos_theta` or `maximum_squared` is `NaN` (matching `vmax_junction_jd >= 0.0f`), and derive `jerk` via `get_axis_max_jerk_with_jd` when `junction_deviation > 0.0`.

## Non-Emulated Upstream Undefined Behavior and Viewer-Data Boundary

- **Viewer / `MoveVertex` boundary (`GCodeProcessor.cpp:5277,7879`):** On single-axis `NaN` commands (`G1 ENaN`, `G1 XNaN`), returning early on `max_abs_delta == 0.0f` ensures no `NaN` `MoveVertex` is stored. On multi-axis commands where another axis carries a non-zero finite or infinite delta (such as `G1 XNaN YInf`), Ares preserves upstream `GCodeProcessor.cpp:5277,7879` `MoveVertex` parity and leaves `crates/ares-vgcode` unchanged.
- **Float-to-int overflow UB (`G1 YInf`, `G1 Z-Inf`, `G1 EInf`, `G4 SInf`):** Upstream emits `M73 P-2147483648 R-2147483648` and `; estimated printing time (normal mode) = -2147483648s` via x86 float-to-int UB; Ares retains its safe `SliceError::NonFiniteFeedrate` refusal (`exit 156`).
- **Zero-distance division after `X=NaN` (`GCodeProcessor.cpp:5408-5409`):** A follow-up finite move after `G1 XNaN` hits `assert(distance != 0.0f); float inv_distance = 1.0f / distance;` (`SIGABRT` in debug builds, `+inf` lookahead corruption in release builds); Ares does not emulate `1.0f / 0.0f` lookahead corruption.
- **Arc discretization hang (`G2 X10 Y10 I1 JNaN F1200`):** Upstream hangs indefinitely in `GCodeProcessor.cpp:6248-6295` (`process_G2_G3`); Ares completes cleanly without hanging.

# Pressure-Equalizer Accel-Segment Comment Clearing and Adaptive-PA Pipeline Race Exclusion

## 1. Pressure-Equalizer Accel-Then-Decel Inline Comment Clearing

### Upstream boundary

Pin OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

In `OrcaSlicer/src/libslic3r/GCode/PressureEqualizer.cpp:601-611`, the accel-then-decel peak split in `PressureEqualizer::output_gcode_line` emits the original line's trailing inline G-code comment (`const char *comment`) only on the first acceleration sub-segment and immediately clears it:

```cpp
for (size_t i = 1; i <= nSegments; ++i) {
    ...
    push_line_to_output(line_idx, ..., comment);
    comment = nullptr;
    memcpy(line.pos_start, line.pos_end, sizeof(float)*5);
}
```

The subsequent acceleration sub-segments, the steady segment (`:619`), and the deceleration sub-segments (`:636`) all pass `nullptr`, so an inline comment such as `; perimeter` appears once on the first split move rather than repeating on every acceleration sub-segment.

### Ares boundary

- Destination: `crates/ares-core/src/project_slice/pressure_equalizer/emitter/split.rs` (`emit_accel_then_decel`).
- Prior behavior: `emit_accel_then_decel` bound `comment` immutably and forwarded `comment` on every iteration of `for i in 1..=segments`, duplicating inline comments across all acceleration sub-segments whenever `gcode_comments = 1` and a move takes the accel-then-decel split (whereas `emit_single_slope` already cleared `comment = None;` after the first segment).
- Included behavior: Make `comment` mutable in `emit_accel_then_decel` and set `comment = None;` immediately after `push_line_to_output`, matching `PressureEqualizer.cpp:608-609`.
- Deferred / unchanged behavior: Rate-slope computation, feedrate quantization, steady/decel segment emission, single-slope fallback, and marker emission remain unchanged.

---

## 2. Architecture Exclusion — Upstream `AdaptivePAProcessor::m_last_predicted_pa` TBB Data Race (UB)

### Upstream boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:5246, 5248, 5340, 5342`: `tbb::parallel_pipeline(12, source & generator & [pressure_equalizer &] cooling & fan_mover & pa_processor_filter & output)` executes `generator` (`GCode::process_layer`) and `pa_processor_filter` (`AdaptivePAProcessor::process_layer`) as distinct `serial_in_order` filters on concurrent TBB worker threads with up to 12 in-flight layer tokens.
- `OrcaSlicer/src/libslic3r/GCode.cpp:11484`: `GCode::set_filament_pressure_advance` (invoked inside `generator` on toolchanges) calls `m_pa_processor->resetPreviousPA(m_config.pressure_advance.get_at(fi))`, writing the plain non-atomic `double AdaptivePAProcessor::m_last_predicted_pa` (`OrcaSlicer/src/libslic3r/GCode/AdaptivePAProcessor.hpp:56, 84`) with no synchronization.
- `OrcaSlicer/src/libslic3r/GCode/AdaptivePAProcessor.cpp:319-321`: `AdaptivePAProcessor::process_layer` (invoked inside `pa_processor_filter`) concurrently reads and writes the same non-atomic `m_last_predicted_pa`.

### Measured evidence (OrcaSlicer 2.5.0)

On `tests/parity/bbl-layer-object-labels/differing-heights.3mf` (2 filaments, `enable_pressure_advance = [1, 1]`, `pressure_advance = [0.03, 0.05]`, `adaptive_pressure_advance = [1, 1]`):

- **Official multi-threaded lane (4 CPUs):**
  - With `max_volumetric_extrusion_rate_slope = 3`: 10 consecutive runs produced **10 distinct SHA-256 hashes**, differing exclusively in spurious or omitted `M900 K0.03` / `M900 K0.05` lines caused by the race between `generator` and `pa_processor_filter`.
  - With `max_volumetric_extrusion_rate_slope = 0`: 5 consecutive runs produced **3 distinct SHA-256 hashes** (`3 + 1 + 1`), again differing exclusively in `M900` lines.
- **Seeded single-threaded lane (`ORCA_REPLAY_SEED=0`):**
  - Without `PressureEqualizer`, each layer token runs `generator(L)` through `pa_processor_filter(L)` before `generator(L+1)`, matching Ares `crates/ares-core/src/project_slice/gcode_emit/adaptive_pa.rs` byte-for-byte.
  - With `PressureEqualizer`, `PressureEqualizer::process_layer` (`OrcaSlicer/src/libslic3r/GCode/PressureEqualizer.cpp:186-198`) buffers one layer in `m_layer_results` before emitting the previous layer, causing `generator(L+1)` to overwrite `m_last_predicted_pa` before `pa_processor_filter(L)` processes layer `L`.

### Decision

Ares **does not emulate** either the unsynchronized C++11 data race across `tbb::parallel_pipeline` threads or the single-threaded 1-layer `PressureEqualizer` buffer lag corruption of `m_last_predicted_pa`. `crates/ares-core/src/project_slice/gcode_emit/adaptive_pa.rs` retains deterministic per-layer reset semantics matching the race-free non-equalizer single-threaded pipeline.

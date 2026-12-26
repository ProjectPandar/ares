# Overhang curled-perimeter speed rounding with empty `prev_curled`

## Upstream boundary

- **Revision:** OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
- **Files and functions:**
  - `OrcaSlicer/src/libslic3r/GCode/ExtrusionProcessor.hpp:595-612, 643-712` (`ExtrusionQualityEstimator::estimate_extrusion_quality`)
  - `OrcaSlicer/src/libslic3r/GCode.cpp:9768-9780, 10186-10282` (`GCode::extrude_path` segmented speed emission)

In `estimate_extrusion_quality`, each extended point computes:

```cpp
float extrusion_speed = std::min(calculate_speed(curr.distance), calculate_speed(next.distance));
extrusion_speed = std::min(extrusion_speed, original_speed);

if (slowdown_for_curled_edges) {
    float curled_speed = calculate_speed(artificial_distance_to_curled_lines);
    extrusion_speed = std::min(curled_speed, extrusion_speed);
}
```

`calculate_speed(0.0f)` returns `round(original_speed)` (`ExtrusionProcessor.hpp:597-598, 611`).
When `slowdown_for_curled_edges` is enabled, that `std::min(curled_speed, extrusion_speed)` runs
**unconditionally**, even when the lower layer has no curled lines (`prev_curled.empty()`, so
`artificial_distance_to_curled_lines == 0.0f`). Whenever `curr.distance` and `next.distance`
interpolate to a band speed above `original_speed` and `original_speed` is fractional with
`round(original_speed) < original_speed` (for example `40.336133 mm/s` volumetric-clamped on
`FELIX Food Single/Double 0.50mm nozzle` with `overhang_2_4_speed = 50`), clamping against
`calculate_speed(0.0f)` rounds `processed_points[i].speed` down to `40.0 mm/s` (`G1 F2400`).
When segmented emission is entered (for instance due to an overhang-fan transition),
`GCode.cpp:10197` emits `G1 F2400` and `GCode.cpp:10279-10281` immediately restores
`G1 F2420.168` (`|F - new_speed| <= 60`).

## Rust destination boundary

- **Destination:** `crates/ares-core/src/project_slice/gcode_emit/motion/overhang.rs` (`process_points`)
- **Change:** Keep `CurledFilter` (`malformation_filter.rs`) as the spatial pre-filter that skips
  computing non-zero `artificial` distance when `previous_curled` is empty or distant, but apply
  `speed = speed.min(speed_for_distance(artificial, sections, original_speed))` under
  `if request.options.slowdown_for_curled_perimeters` rather than inside
  `if let Some(filter) = curled_filter`.
- **Fast-path early returns (`overhang.rs:139-179`):** Unchanged. `base_speed_unchanged` already
  checks `(original_speed.round().min(original_speed) - request.original_speed).abs() <= 1.0`,
  which is always `<= 0.5 <= 1.0`; therefore `calculate_speed(0.0f)` cannot by itself trigger
  `speed_changes` (`> 1.0 mm/s`) when a path is otherwise unsegmented.

## Included and deferred behavior

- **Included:** Unconditional `calculate_speed(artificial_distance_to_curled_lines)` clamping in
  `process_points` whenever `slowdown_for_curled_perimeters` is enabled, matching
  `ExtrusionProcessor.hpp:703-706`.
- **Deferred / out of scope:** Curled-line detection (`curl.rs`), `CurledFilter` grid bounds,
  `CoolingBuffer` feedrate deduplication, and `GCode.cpp:10276-10282` delta-60 speed-reset logic
  (all already match upstream on this boundary). The existing `overhang` module remains a direct
  port of `ExtrusionQualityEstimator::estimate_extrusion_quality` with no Ares-owned pipeline logic.

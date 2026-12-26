# `wipe_before_external_loop` Clipped Loop Endpoints (`GCode::extrude_loop`)

## Upstream owner and Rust destination

This is a source-cited `libslic3r` `GCode` rewrite slice, not an Ares-owned wiping policy.

- `OrcaSlicer/src/libslic3r/GCode.cpp:8581-8584` calls `loop.clip_end(clip_length, &paths)` (`ExtrusionEntity.cpp:330-345`) before evaluating `wipe_before_external_loop`.
- `OrcaSlicer/src/libslic3r/GCode.cpp:8603-8630` gates on `paths.front().size() > 1 && paths.back().size() > 1 && paths.front().role() == erExternalPerimeter && region_perimeters.size() > 1`, computes `is_full_loop_ccw` from the unclipped `loop.polygon().is_counter_clockwise()`, and reads `current_point = paths.front().polyline.points.front()`, `previous_point = paths.front().polyline.points[1]`, and `next_point = paths.back().polyline.points.back()` (falling back to the penultimate vertex of `paths.back()` when `next_point == current_point`) from the already-clipped `paths`.

Exact Rust destination:
- `crates/ares-core/src/project_slice/gcode_emit/motion/loop_paths.rs` (pass `(path_count, remaining_clip)` computed by the clip loop into `wipe_before_external::append`).
- `crates/ares-core/src/project_slice/gcode_emit/motion/loop_paths/wipe_before_external.rs` (extracted submodule owning `wipe_before_external` emission, reusing `inward::clipped_last`).
- `crates/ares-core/src/project_slice/gcode_emit/motion/loop_paths/inward.rs` (expose `clipped_last` as `pub(super)`).

## Defect and scope

`append_wipe_before_external` previously received the unclipped `loop_` and read `previous = first.polyline.points[1]` and `last = paths.last()` from the unclipped loop while computing `next` via `clipped_loop_end`. When `clip_length` clips a short outer-wall loop down to a single 2-point segment `[p0, p_clipped]`, upstream's `paths.front()` and `paths.back()` are the same 2-point path, so `previous_point == next_point == p_clipped`, `current_point.ccw_angle(a, b)` returns `2 * PI`, and the wipe vector rotates by `±120°`. Reading unclipped `points[1]` made `a` (`p_clipped`) and `b` (unclipped `points[1]`) collinear-but-unequal, producing `~0°` rotation and moving the de-retraction point in the wrong direction. Similarly, when clipping drops whole trailing subpaths, `paths.back()` must refer to the clipped surviving tail `&paths[path_count - 1]`.

- **Included:** Extract `wipe_before_external` into `motion/loop_paths/wipe_before_external.rs`, clip `&paths[path_count - 1]` with `inward::clipped_last`, read `first_points` from the clipped tail when `path_count == 1`, and apply upstream's `size > 1` checks to the clipped front and back paths while keeping `loop_is_counter_clockwise(&loop_.paths)` on the unclipped loop.
- **Deferred / out of scope:** `wipe_inward::finish_loop` and `state.wipe_path` tracking remain untouched.

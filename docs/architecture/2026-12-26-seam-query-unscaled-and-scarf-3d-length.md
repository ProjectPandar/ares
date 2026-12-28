# Seam Query Single-Precision Unscaling and 3D Scarf Path Length

## Scope

Two upstream `libslic3r` parity slices covering seam perimeter lookup precision
and sloped scarf path length measurement on Z-contoured loops.

## 1. Seam Perimeter Lookup Query Precision

- **Upstream source**:
  - `OrcaSlicer/src/libslic3r/GCode/SeamPlacer.cpp:2356` (`SeamPlacer::place_seam`):
    `Vec2f unscaled_p = unscaled<float>(closest_point.foot_pt);`
  - `OrcaSlicer/src/libslic3r/GCode/SeamPlacer.cpp:2378` (`SeamPlacer::place_seam`):
    `pick_nearest_seam_point_index(..., unscaled<float>(last_pos))`
  - `OrcaSlicer/src/libslic3r/Point.hpp:711-714`:
    `unscaled<float>(v)` computes `v.cast<float>() * float(SCALING_FACTOR)`.
- **Ares destination**:
  - `crates/ares-core/src/project_slice/seam_placement/alignment/preparation.rs`
    (`PerimeterAssociation::closest_perimeter`)
  - `crates/ares-core/src/project_slice/seam_placement/placement.rs`
    (`closest_perimeter_index`)
  - `crates/ares-core/src/project_slice/seam_placement/runtime/nearest.rs`
    (`place_nearest_penalized` perimeter lookup query and `last_pos` cursor)
- **Included behavior**:
  - Convert scaled integer coordinates to `f32` and multiply by
    `scale.factor() as f32` for the `points_tree` lookup query and nearest-seam
    cursor, matching `unscaled<float>` rather than narrowing `f64` `unscale`.
  - Keep `seam_candidates.rs` candidate coordinates and `walk_along` on
    `scale.unscale(...) as f32`, matching `unscale(...).cast<float>()` at
    `SeamPlacer.cpp:729` and `SeamPlacer.cpp:2424-2425`.
- **Deferred behavior**:
  - No changes to candidate generation, visibility scoring, alignment, or BVH
    construction.

## 2. 3D Euclidean Length in Sloped Scarf Loop Construction and Clipping

- **Upstream source**:
  - `OrcaSlicer/src/libslic3r/ExtrusionEntity.cpp:62-64` (`ExtrusionPath::length()`),
    `539-541` (`trimmed_length`), `554` (`handle_line` subdivision),
    `594` (`path_len`), `650` (`clip_end`), `664-672` (`clip_front`),
    `685-691` (`ExtrusionLoopSloped::slope_path_length()`).
  - `OrcaSlicer/src/libslic3r/MultiPoint.cpp:442-450` (`MultiPoint3::length()`).
  - `OrcaSlicer/src/libslic3r/Line.hpp:235` (`Line3::length()`):
    `(this->a - this->b).cast<double>().norm()`.
- **Ares destination**:
  - `crates/ares-core/src/project_slice/gcode_emit/motion/scarf.rs`
    (`point_distance` used by `path_length` and `detail_segment`).
- **Included behavior**:
  - Include the `z` delta in `point_distance` so loop length, slope splitting,
    subdivision, `slope_path_length` (`0.4` inner-wall front clip), and front/end
    clipping match `MultiPoint3::length()` / `Line3::length()` on Z-contoured
    loops (`zaa_enabled`).
- **Deferred behavior**:
  - Keep `scarf/eligibility.rs` (`ExtrusionLoop::is_smooth`,
    `ExtrusionEntity.cpp:382-437`) in 2D because upstream calls `polygon()`.
  - No changes to `scarf/trim.rs`, `scarf/split.rs`, or `clip_end_points`, which
    already measure 3D distances.

# Arachne `WallToolPathsParams` Single-Precision Narrowing

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Arachne/WallToolPaths.hpp:29-36` (`Arachne::WallToolPathsParams`): declares all six floating-point fields (`min_bead_width`, `min_feature_size`, `min_length_factor`, `wall_transition_length`, `wall_transition_angle`, `wall_transition_filter_deviation`) as `float` (`f32`).
- `OrcaSlicer/src/libslic3r/Arachne/WallToolPaths.cpp:52-75` (`make_paths_params`): evaluates `percent * 0.01 * min_nozzle_diameter` in `double` and assigns the result to the `float` member, narrowing to IEEE-754 single precision before storing.
- `OrcaSlicer/src/libslic3r/Point.hpp:673-678` (`scaled<coord_t>(float)`): converts the narrowed `float` value to integer `coord_t` by dividing in single precision (`Tout(v / Tin(SCALING_FACTOR))`, with `SCALING_FACTOR` narrowed to `float`) and truncating toward zero. For `65% * 0.4 mm = 0.26` -> `0.25999999046325684_f32` -> `259999`; for `40% * 0.4 mm = 0.16` -> `0.1599999964237213_f32`, single-precision division by `float(0.000001)` yields `160000`, whereas double division would truncate to `159999`. Scaling the un-narrowed `f64` directly shifts emitted `; LINE_WIDTH:` values and volumetric feedrates.
- `OrcaSlicer/src/libslic3r/Arachne/WallToolPaths.cpp:703` (`WallToolPaths::removeSmallLines`): evaluates `min_width * m_params.min_length_factor` as `int64_t * float`, promoting `min_width` to `f32` before truncating back to `coord_t`.
- `OrcaSlicer/src/libslic3r/Fill/FillConcentric.cpp:135-143` and `FillConcentricInternal.cpp:47-55`: populate `WallToolPathsParams` through the same `float` members before passing them into `WallToolPaths`.

## Rust Destination Boundary

- `crates/ares-core/src/geometry/coord.rs` (`CoordinateScale::checked_scale_f32`): reproduce `Point.hpp:673-678` single-precision division by `float(SCALING_FACTOR)` before truncating to `coord_t`.
- `crates/ares-core/src/project_slice/perimeters/arachne/config.rs` (`make_paths_params`): narrow `percent * 0.01 * min_nozzle_diameter` through `f32` before `scale.checked_scale_f32(...)`, and narrow `min_length_factor` through `f32` (joining the existing `wall_transition_angle as f32` narrowing in `walls.rs` and `top_surface.rs`).
- `crates/ares-core/src/arachne/wall_toolpaths/postprocess.rs` (`remove_small_lines`): perform `min_width * min_length_factor` in `f32` before converting to `i64`.
- `crates/ares-core/src/project_slice/fill_entities/concentric/generate.rs`: narrow `min_bead_width`, `min_feature_size`, `transition_length`, and `transition_filter_deviation` through `f32` before `scale.checked_scale_f32(...)`.

## Included and Deferred Behavior

- **Included:** Matching upstream `WallToolPathsParams` single-precision narrowing for perimeter and concentric-fill Arachne wall generation and `removeSmallLines`.
- **Deferred:** `BeadingStrategy` math, `SkeletalTrapezoidation` discretization, `VariableWidth` splitting, and unrelated fill or perimeter options.

# Belt Band-Split Arc-Clipped Endpoint Projection

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Polyline.cpp:692-735` (`Polyline3::clip_end`): clips the polyline tail by `distance` and, when `fitting_result` is non-empty and its final remaining segment is an arc move (`Arc_move_ccw` or `Arc_move_cw`), projects `this->points.back()` onto the fitted arc circle via `arc_data.clip_end`.
- `OrcaSlicer/src/libslic3r/GCode.cpp:8579-8615,9226-9265` (`GCode::extrude_loop`, `GCode::_extrude`, `GCode::belt_cut_at_band_edges`): `extrude_loop` applies `clip_end(seam_gap)` *before* `_extrude` splits the path across belt height bands. Even though `GCode::should_disable_arc_fitting()` suppresses `G2`/`G3` output on tilted belts (`GCode.cpp:10058`), `belt_cut_at_band_edges` operates on the already-projected integer endpoint, so `set_last_pos` and `Wipe::wipe` (`GCode.cpp:701-740`) both observe the arc-projected endpoint.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/path/belt_split.rs` (`belt_split::emit`): when `properties.end_clip > 0.0` and `properties.fitting` is non-empty, project the clipped polyline endpoint onto the fitted arc via `arc::clip_fitting_end` *before* `split(...)` divides the path into belt height-band pieces and clears `end_clip`.

## Included and Deferred Upstream Behavior

- **Included**: projecting the `seam_gap`-clipped polyline endpoint onto the retained fitted arc before belt band splitting, matching `Polyline3::clip_end` (`Polyline.cpp:714-730`) for both single-piece and multi-piece belt paths and keeping `last_scaled_position` and `Wipe::wipe` segment lengths bit-identical to upstream.
- **Deferred**: emitting `G2`/`G3` moves on inclined belts remains disabled, matching `GCode::should_disable_arc_fitting()` (`GCode.hpp:447`, `GCode.cpp:10058`).

## Compatibility Shell Status

Previously `motion/path.rs` ran `clip::clip_end` before `belt_split::emit`, while deferring `arc::clip_fitting_end` to `emit_piece`; when `belt_split::emit` split a path into two or more pieces it cleared `end_clip = 0.0`, skipping the arc endpoint projection entirely. Moving the projection ahead of `belt_split::split` restores the upstream `Polyline3::clip_end` -> `belt_cut_at_band_edges` ordering.

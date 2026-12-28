# Travel Z Restoration and Lift Reset Outside the Lift Band

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCodeWriter.cpp:936-978` (`GCodeWriter::eager_lift`): when the current writer Z is outside `retract_lift_above`/`retract_lift_below`, `target_lift` becomes 0 and the call still records `m_lifted = 0` and `m_to_lift = 0`.
- `OrcaSlicer/src/libslic3r/GCode.cpp:10886-10895` (`GCode::retract`): the eager lift runs when `needs_lift && can_lift`; height-band eligibility is evaluated inside `eager_lift`, not as a caller-side skip.
- `OrcaSlicer/src/libslic3r/GCodeWriter.cpp:1279-1293` (`GCodeWriter::will_move_z`) and `:1115-1139` (`GCodeWriter::travel_to_xyz` final branch): with no pending lift, a known position, and a destination Z that differs from the writer Z, the final branch performs an actual XYZ move (and clears the lift); only `will_move_z == false` collapses to the XY-only move.
- `OrcaSlicer/src/libslic3r/GCodeWriter.cpp:685-707` (`travel_to_xyz` pending-lift branch): the pending-lift case keeps its raised target before the final-branch decision.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/path/start_travel/approach/move_emit.rs` (`emit_approach_move` final fallback): when the position is known, no pending lift/slope/layer-change path applies, and `travel_will_move_z(state, leg_z)` is true, emit the full XYZ move with the final travel feedrate instead of the XY-only same-Z move. No-slope detour legs in `waypoints.rs` remain XY-only after the first leg, matching `GCode.cpp:10666-10687`.
- `crates/ares-core/src/project_slice/gcode_emit/motion/travel.rs` (`retract_for_timelapse`, `retract_for_wrapping`): call `lift::append_eager` whenever `needs_lift && lift::enforce_allows_lift(state)`; `append_eager` already evaluates the height band and resets the recorded lift to zero when outside it.

## Included and Deferred Upstream Behavior

- **Included**: restoring a missing destination Z move when the writer is at a stale lifted Z with zero recorded lift, and resetting the recorded lift when a timelapse/wrapping eager lift is called outside the configured lift band.
- **Deferred**: no change to pending-lift, slope-lift, or spiral-vase lift scheduling; `retract_for_toolchange` and `append_spiral_vase` remain with their existing lift path.

## Compatibility Shell Status

`move_emit.rs` previously fell through to the XY-only same-Z branch for a known position whenever `first_position` was false, even when `will_move_z` required Z restoration. `retract_for_timelapse`/`retract_for_wrapping` previously skipped `append_eager` whenever `is_allowed_at` failed, leaving a stale recorded lift outside the height band.

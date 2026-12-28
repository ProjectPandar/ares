# Spiral Vase Orientation for Variable-Width Infill Loops

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:8528-8536` (`GCode::extrude_loop`):
  - Before splitting a closed `ExtrusionLoop` at `last_pos`, `GCode::extrude_loop` checks `m_spiral_vase->enable()`.
  - When spiral vase mode is enabled and `loop.role() != erlhHole`, upstream enforces the loop's winding direction according to `m_config.wall_direction`:
    - `WallDirection::AUTO` or `WallDirection::CCW`: `loop.make_counter_clockwise()`
    - `WallDirection::CW`: `loop.make_clockwise()`
  - Because `GCode::extrude_loop` is the shared emission entry point for all `ExtrusionLoop` entities—including closed infill/gap-fill loops produced by variable-width/monotonic/concentric infill and ironing—those loops receive the same spiral-vase orientation step as perimeter, skirt/brim, and support loops.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion.rs` (`emit_variable_width_entity`, `GapFillEntity::Loop` arm):
  - Calls `crate::project_slice::perimeters::classic::entity_collections::orient_loop(&mut loop_, state.options.wall_direction, true, false)` when `state.spiral_vase` is active, immediately before `place_nearest_projection`.
  - Aligns `emit_variable_width_entity` with the other three loop-emission paths that already perform the `GCode.cpp:8528-8536` orientation step:
    - `crates/ares-core/src/project_slice/gcode_emit/motion/perimeter.rs`
    - `crates/ares-core/src/project_slice/gcode_emit/motion/skirt_brim.rs`
    - `crates/ares-core/src/project_slice/gcode_emit/motion/support.rs`

## Included Behavior

- Orienting closed `GapFillEntity::Loop` entities (`ExtrusionLoopRole::Internal`) in `emit_variable_width_entity` to `CounterClockwise` (`wall_direction = auto` / `ccw`) or `Clockwise` (`wall_direction = cw`) when `state.spiral_vase` is true, prior to seam projection (`place_nearest_projection`).
- Covers spiral-vase closed infill loops across monotonic bottom/top solid corner loops, concentric solid infill loops, concentric ironing loops, and gap-fill loops.

## Deferred Behavior

- None within `GCode::extrude_loop` spiral-vase orientation (`GapFillEntity::Loop` always constructs `ExtrusionLoopRole::Internal`, never `ExtrusionLoopRole::Hole`, and `motion/perimeter.rs`, `motion/skirt_brim.rs`, and `motion/support.rs` already implement the same guard).
- Non-spiral-vase loop seam placement and perimeter winding rules remain unchanged.

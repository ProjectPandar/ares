# Spiral-Vase Non-Hole Loop Orientation (`GCode::extrude_loop`)

## Upstream owner and Rust destination

This is a source-cited `libslic3r` `GCode::extrude_loop` rewrite slice, not an Ares-owned spiral-vase loop policy.

- `OrcaSlicer/src/libslic3r/GCode.cpp:8517-8536` (`GCode::extrude_loop`) normalizes every non-hole `ExtrusionLoop` to `m_config.wall_direction` before calling `loop.split_at(last_pos, false)` when `m_config.spiral_mode` is enabled:
  ```cpp
  bool is_hole = (loop.loop_role() & elrHole) == elrHole;

  if (m_config.spiral_mode && !is_hole) {
      if (m_config.wall_direction == WallDirection::CounterClockwise)
          loop.make_counter_clockwise();
      else
          loop.make_clockwise();
  }
  ```
- Upstream `GCode::extrude_loop` is shared by perimeter loops, skirt loops (`Print.cpp:4133`, `elrSkirt`), brim loops (`Brim.cpp:913` -> `ExtrusionEntity.hpp:689`, `elrDefault`), and support loops.

Exact Rust destination:
- `crates/ares-core/src/project_slice/gcode_emit/motion/perimeter.rs:119-128`
- `crates/ares-core/src/project_slice/gcode_emit/skirt/geometry.rs` (`orient_for_spiral`)
- `crates/ares-core/src/project_slice/gcode_emit/skirt.rs:159-165`
- `crates/ares-core/src/project_slice/gcode_emit/motion/skirt_brim.rs:33-41`

## Defect and scope

`motion/support.rs:227` already applies `state.spiral_vase.then_some(state.options.wall_direction)` before splitting support loops, while the other three `extrude_loop` ports (`motion/perimeter.rs`, `skirt.rs`, and `motion/skirt_brim.rs`) split the loop without normalizing its winding. As a result, odd layers reversed by `overhang_reverse` in `spiral_mode` (Classic and Arachne, CCW and CW) and skirt or brim loops under `spiral_mode` + `wall_direction = cw` emit in the opposite winding from Native.

- **Included:** Enforce `state.options.wall_direction` on non-hole perimeter loops (`role != ExtrusionLoopRole::Hole`), skirt loops, and brim loops before nearest-point splitting when `state.spiral_vase` is enabled.
- **Deferred / out of scope:** `motion/support.rs` (already conforms) and `layers/brim_emit.rs` (untouched).

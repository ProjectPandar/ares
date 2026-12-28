# GCodeWriter::travel_to_xyz Final-Branch Feedrate Selection

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCodeWriter.cpp:980-1143` (`GCodeWriter::travel_to_xyz`)
- `OrcaSlicer/src/libslic3r/GCodeWriter.hpp:223-230` (`GCodeWriter::uses_pointwise_travel_speed`)
- `OrcaSlicer/src/libslic3r/GCode.cpp:3483-3496` (`m_writer.set_first_layer_point_test` for `belt_printer`)

In `GCodeWriter::travel_to_xyz`, upstream computes two travel speeds:

1. `travel_speed` (`GCodeWriter.cpp:993-994`): selects `initial_layer_travel_speed` when `point_on_first_layer(...)` holds and `travel_speed` otherwise. It is used inside the deferred-lift block (`std::abs(m_to_lift) > EPSILON`, `:1001-1095`), while the no-Z-move branch (`!force_z && !will_move_z(point.z())`, `:1096-1105`) delegates to `travel_to_xy`, which performs the same first-layer check (`:890-892`).
2. `final_travel_speed` (`GCodeWriter.cpp:995-999`): selects `travel_speed` only when `uses_pointwise_travel_speed()` is true, and otherwise emits raw `config.travel_speed.get_at(m_cached_extruder_idx)`. It governs every leg of the final actual-Z branch (`:1115-1139`: `has_axis_remap()`, unclear-position XY leg before `_travel_to_z`, and clear-position combined XYZ move).

`uses_pointwise_travel_speed()` (`GCodeWriter.hpp:230`) returns `bool(m_first_layer_point_test)`. In OrcaSlicer 2.5.0, only belt printers install `m_first_layer_point_test` (`GCode.cpp:3483`). Consequently, on non-belt printers with `initial_layer_travel_speed != travel_speed` (for example `by object` transitions from an earlier object down to a later object's Layer 0, or Layer-0 actual-Z slope/detour moves without a pending lift), `travel_to_xyz`'s final branch emits raw `travel_speed`, not `initial_layer_travel_speed`.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/path/start_travel/approach/waypoints.rs`:
  - Shared `final_travel_feedrate(state, point)` helper implementing `GCodeWriter.cpp:997-999` (`state.pointwise_travel_feedrate(point)` when `state.belt.is_some()`, `state.options.travel_feedrate` otherwise).
  - `emit_travel_to_xyz` actual-Z branch and `emit_detour_waypoints` actual-Z final leg.
- `crates/ares-core/src/project_slice/gcode_emit/motion/path/start_travel/approach/move_emit.rs`:
  - `emit_approach_move` actual-Z final-branch sites: `layer_change_travel && state.extruder.retracted`, `cancelled_lift`, `layer_change_travel`, and `slope_start_z.is_some()` (both unclear-position XY leg and clear-position combined XYZ leg).

## Included and Deferred Upstream Behavior

- **Included**:
  - Aligning all four missed `travel_to_xyz` final-branch call sites (`move_emit.rs` retracted layer-change travel, `move_emit.rs` `slope_start_z` XY and XYZ legs, `waypoints.rs` `emit_travel_to_xyz` actual-Z branch, and `waypoints.rs` `emit_detour_waypoints` actual-Z final leg) with `GCodeWriter.cpp:995-999,1115-1139`.
  - Preserving pointwise first-layer travel speed on belt printers (`GCode.cpp:3483-3496`).
- **Deferred / Unchanged**:
  - The deferred-lift block (`GCodeWriter.cpp:1001-1095`), pure-XY `travel_to_xy` (`:890-892`), and `_travel_to_z` (`:1175-1184`) already match upstream and are not changed.
  - Existing Ares `move_emit` / `waypoints` approach dispatch remains the structured Rust mirror of `GCodeWriter::travel_to_xyz`.

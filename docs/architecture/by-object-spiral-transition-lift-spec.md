# Sequential `by_object` Spiral-Vase Transition Lift Spec

## Upstream Source Boundary
- **Files & functions**:
  - `OrcaSlicer/src/libslic3r/GCode.cpp:4687-4690` (`process_layer` / sequential same-tool object transition: `this->retract()`, `m_writer.travel_to_z(m_max_layer_z + z_hop)`, `this->travel_to(Point(0, 0), erNone, "move to origin position for next object")`)
  - `OrcaSlicer/src/libslic3r/GCode.hpp:309`, `GCode.cpp:10838-10896` (`GCode::retract` default `LiftType::NormalLift` -> `m_writer.lazy_lift(lift_type, m_spiral_vase != nullptr)`)
  - `OrcaSlicer/src/libslic3r/GCodeWriter.cpp:901-932, 1156-1173, 1279-1294` (`GCodeWriter::lazy_lift` spiral-vase eager lift branch, `travel_to_z`, `will_move_z`)

## Rust Destination Boundary
- `crates/ares-core/src/project_slice/gcode_emit/motion/travel.rs` (`transition_retract`)
- `crates/ares-core/src/project_slice/gcode_emit/motion/origin.rs` (`travel_to_same_tool_origin`)

## Included Upstream Behavior
During a sequential `by_object` same-tool object-to-object transition (`GCode.cpp:4687-4690`):
1. `this->retract()` calls `GCodeWriter::lazy_lift(LiftType::NormalLift, m_spiral_vase != nullptr)`.
   - When `m_spiral_vase != nullptr`, `m_lifted == 0`, `m_to_lift == 0`, and `target_lift > 0` (within `retract_lift_above`/`below` and `retract_lift_enforce`), `lazy_lift` **immediately** sets `m_lifted = target_lift` and emits `_travel_to_z(m_pos(2) + target_lift, "lift Z")`.
   - When `m_spiral_vase == nullptr`, `lazy_lift` defers `m_to_lift = target_lift` with `LiftType::NormalLift`.
2. `m_writer.travel_to_z(m_max_layer_z + z_hop)` then checks `will_move_z(z)`:
   - When `z > m_pos(2)` (including 1 ULP from accumulated spiral Z steps, e.g. `14.399999999999999 < 14.4` at `0.2mm` layer height), `travel_to_z` emits the unannotated clearance Z move and resets `m_lifted = 0`.
   - When `nominal_z <= z <= m_pos(2)` (e.g. exact `14.4` at `0.4mm` layer height), `travel_to_z` emits no move and reduces `m_lifted` to `0` (`std::abs(m_lifted) < EPSILON`).
3. `this->travel_to(Point(0, 0), ...)` emits travel acceleration/jerk and calls `this->retract()` (via `retract_for_origin_travel` -> `schedule_retract_tail`), which sees `m_lifted == 0 && m_to_lift == 0` and emits the spiral-vase eager lift (`; lift Z`) before the origin XY move.

Previously, `transition_retract` unconditionally called `schedule_normal(state)` (deferring a pending lift instead of materializing the spiral-vase lift), and `travel_to_same_tool_origin` compensated with an ad-hoc `pending_lift.take()` block after `begin_path_travel`. That omitted the initial `; lift Z` move from `GCode.cpp:4687` (and masked the missing `; lift Z` comment on exact-Z multiples when `gcode_comments = 0`).

Updating `transition_retract` to emit `lift::append_spiral_vase` when `state.spiral_vase` is active (with `lifted_amount <= 0.0 && pending_lift.is_none()`) and removing the temporary `origin.rs` spiral workaround aligns both `GCode.cpp:4687` and `GCode.cpp:4689-4690` directly with upstream.

## Deferred Adjacent Behavior
- Non-spiral `transition_retract` continues to defer `LiftMode::Normal` via `schedule_normal(state)`.
- Toolchange sequential transitions (`travel_to_changed_tool_origin`) are unaffected.

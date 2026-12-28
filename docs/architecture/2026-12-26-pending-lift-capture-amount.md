# Deferred Z-Hop Distance Capture Across Extruder Toolchanges

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:11062` & `GCode.cpp:10868-10895`: `GCode::set_extruder` invokes `this->retract(true, false)` before switching the active extruder with `m_writer.toolchange(...)`. Inside `GCode::retract`, `needs_lift` is true because `toolchange` is set, so `m_writer.lazy_lift(LiftType::NormalLift, ...)` runs while the outgoing extruder is still active.
- `OrcaSlicer/src/libslic3r/GCodeWriter.cpp:905-932`: `GCodeWriter::lazy_lift` evaluates `retract_lift_above`, `retract_lift_below`, and `target_lift = this->config.z_hop.get_at(filament()->config_index())` on the currently active filament, and stores both `m_to_lift = target_lift` and `m_to_lift_type = lift_type` (`:927-928`).
- `OrcaSlicer/src/libslic3r/GCodeWriter.cpp:1001-1011`: `GCodeWriter::travel_to_xyz` checks `std::abs(m_to_lift) > EPSILON` and raises `dest_point(2) = m_to_lift + m_pos(2)` using the stored `m_to_lift` distance, even when a toolchange between `lazy_lift` and `travel_to_xyz` switched the active extruder to one with a different or zero `z_hop`.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/state.rs` & `motion.rs`:
  - Introduce `PendingLift { mode: LiftMode, amount: f64 }` mirroring upstream `m_to_lift_type` and `m_to_lift`, and change `EmitState::pending_lift` from `Option<LiftMode>` to `Option<PendingLift>`.
- `crates/ares-core/src/project_slice/gcode_emit/motion/travel/lift.rs`:
  - Capture `amount: state.options.z_hop` when scheduling a deferred lift in `schedule_at` and `schedule_lazy`.
  - Gate and compute `raised_z` in `emit_pending` from `pending.amount` instead of re-reading `state.options.z_hop`.
- Pending-lift consumers (`motion/origin.rs`, `motion/exclusion.rs`, `motion/path/start_travel/approach.rs`, `motion/path/start_travel/approach/move_emit.rs`, `motion/path/start_travel/dispatch.rs`):
  - Read `pending.amount` and `pending.mode` instead of re-reading `state.options.z_hop` when checking `> EPSILON` or computing the lifted Z target.

## Included and Deferred Behavior

- **Included**: Capturing and consuming the scheduled `m_to_lift` distance across lazy lifts, including multi-extruder toolchanges where outgoing and incoming extruders have different or zero `z_hop`.
- **Deferred**: `travel_slope` for `SlopeLift`/`SpiralLift` continues to read the active extruder at travel emission time (`GCodeWriter.cpp:1025, 1052`), and eager lifts (`eager_lift`, `GCodeWriter.cpp:936-978`) already apply immediately before toolchange switching.

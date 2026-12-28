# Pre-Layer-0 Z-Travel Feedrate (`GCodeWriter::m_is_first_layer`)

## Upstream owner and Rust destination

This is a source-cited `libslic3r` `GCodeWriter` rewrite slice, not an Ares-owned travel policy.

- `OrcaSlicer/src/libslic3r/GCodeWriter.hpp:36,209` initializes `GCodeWriter::m_is_first_layer` to `true` before any layer change executes.
- `OrcaSlicer/src/libslic3r/GCodeWriter.cpp:58-62` (`GCodeWriter::point_on_first_layer`) falls back to `m_is_first_layer` when no belt point test is installed.
- `OrcaSlicer/src/libslic3r/GCodeWriter.cpp:1175-1184` (`GCodeWriter::_travel_to_z`) and `OrcaSlicer/src/libslic3r/GCodeWriter.cpp:1200-1216` (`GCodeWriter::_spiral_travel_to_z`) resolve `travel_speed_z == 0` using `initial_layer_travel_speed` when `point_on_first_layer` / `m_is_first_layer` is `true`, and `travel_speed` otherwise.
- `OrcaSlicer/src/libslic3r/GCode.cpp:6648-6649` updates `m_writer.set_is_first_layer(first_layer)` at the top of `process_layer`, **before** `change_layer` (`GCode.cpp:6704`) emits the layer-change Z move or deferred lift.

Exact Rust destination:
- `crates/ares-core/src/project_slice/gcode_emit/motion/travel/lift.rs:172-182` (`z_feedrate_at`).
- `crates/ares-core/src/project_slice/gcode_emit/layers/boundary.rs:198` (sync `state.writer_first_layer = first_layer` before `spiral.append_layer_z` and `flush_pending_retract_lift`, matching `GCode.cpp:6649`).
- `crates/ares-core/src/project_slice/gcode_emit/motion/scan.rs:32,76` (align `_travel_to_z` feedrate fallback to `state.writer_first_layer`).

## Defect and scope

`EmitState` already models `GCodeWriter::m_is_first_layer` via `state.writer_first_layer` (initialized `true` at `orchestration/state.rs:193` and updated at `motion/state/layer.rs:54`), while `state.on_first_layer` models `GCode::on_first_layer()` (initialized `false` before layer 0). `z_feedrate_at` checked `state.on_first_layer` instead of `state.writer_first_layer`, causing pre-Layer-0 Z travels (such as prime-tower priming `G1 Z.2` when `travel_speed_z == 0` and `initial_layer_travel_speed != travel_speed`) to emit `travel_speed` instead of `initial_layer_travel_speed`. Syncing `state.writer_first_layer = first_layer` at `layers/boundary.rs:198` ensures Layer 1 `spiral.append_layer_z` and `flush_pending_retract_lift` do not observe a stale `true` from Layer 0 before `motion::begin_layer` runs.

- **Included:** Switch `z_feedrate_at` (`motion/travel/lift.rs:177`) and `motion/scan.rs:32,76` to `state.writer_first_layer`, and sync `state.writer_first_layer = first_layer` at `layers/boundary.rs:198`.
- **Deferred / out of scope:** Belt pointwise feedrate (`state.pointwise_travel_feedrate`) and `PendingLift` scheduling remain unchanged.

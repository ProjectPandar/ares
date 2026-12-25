# Preamble writer reset before initial tool change

## OrcaSlicer boundary

`src/libslic3r/GCode.cpp` and `src/libslic3r/GCodeWriter.cpp`:

- `GCode.cpp:4417-4449`: on Bambu Lab printers (`is_bbl_printers`),
  `m_writer.init_extruder(initial_non_support_extruder_id)` selects the
  initial non-support filament and renders its `filament_start_gcode`
  before `this->preamble()`.
- `GCode.cpp:4469-4490`, `GCode::preamble()` (`GCode.cpp:8444-8455`),
  `GCodeWriter::preamble()` (`GCodeWriter.cpp:281-307`),
  `GCodeWriter::reset_e(true)` (`GCodeWriter.cpp:726-749`), and
  `GCodeWriter::travel_to_z` (`GCodeWriter.cpp:1156-1173,1279-1294`):
  emits the during-print exhaust fan and writer preamble (`G90`, `G21`,
  and `M83`/`M82` with `reset_e(true)`), clears the active extruder's E
  counter when an extruder is already selected, and performs a silent
  `m_writer.travel_to_z(m_config.z_offset.value)` so that any initial
  lift before the first layer change raises from `z_offset` rather than
  `0`.
- `GCode.cpp:4516-4520`: `this->set_extruder(initial_extruder_id, 0.)`
  runs after `this->preamble()`. When `filament_is_support[0]` is true
  and a non-support filament exists,
  `initial_non_support_extruder_id != initial_extruder_id`, so
  `m_writer.need_toolchange(initial_extruder_id)` (`GCodeWriter.cpp:1678-1681`)
  is true and `set_extruder` executes a full initial tool change,
  including its eager `retract(false, false, LiftType::SpiralLift, true)`
  (`GCode.cpp:11348`). When `change_filament_gcode` does not override Z,
  that lift leaves `m_writer.m_pos(2) = z_offset + z_hop` and
  `m_writer.m_lifted = z_hop`.
- `GCode.cpp:4753`: when a wipe tower is enabled,
  `m_writer.travel_to_z(initial_layer_print_height + z_offset)` tests
  `will_move_z` (`GCodeWriter.cpp:1161,1283-1287`). If the target lies
  inside `[m_pos(2) - m_lifted, m_pos(2)]`, no Z move is emitted and
  `m_lifted` is reduced to `m_pos(2) - target` (zeroed below `EPSILON`).
- `GCode.cpp:8466`: at layer 0, `GCode::change_layer(print_z)` tests
  `m_writer.will_move_z(z)`. When `z` lies inside
  `[m_pos(2) - m_lifted, m_pos(2)]`, `will_move_z` returns false and the
  layer-change retraction before `layer_change_gcode` is suppressed.

## Rust boundary

- `crates/ares-core/src/project_slice/gcode_emit/machine.rs`
  (`append_exhaust_and_preamble`): perform `GCode::preamble()`'s silent
  `travel_to_z(z_offset)` and active-extruder `reset_e(true)` directly
  inside `append_exhaust_and_preamble`, which runs at `GCode.cpp:4490`
  for both non-Bambu and Bambu Lab paths (and before
  `tool_transition::initial` at `layer_gcode/startup.rs:211`).
- `crates/ares-core/src/project_slice/gcode_emit/layers/preamble.rs`
  (`emit`): remove the post-`append_print_preamble` `reset_writer` call
  that overwrote `state.writer_z` back to `z_offset` after Bambu Lab's
  initial `set_extruder` had already lifted the nozzle.
- `crates/ares-core/src/project_slice/gcode_emit/motion/tower.rs`
  (`writer_z`): call `update_lift_without_z_move` uniformly on
  suppressed Z moves so `state.lifted` clears together with
  `state.lifted_amount` when `m_lifted` drops below `EPSILON`.

## Included and deferred

- Included: running `GCode::preamble()`'s silent Z/E initialization at
  `GCode.cpp:4490` before any initial `set_extruder` tool change, and
  keeping `state.lifted` synchronized with `state.lifted_amount` on
  suppressed `writer_z` moves.
- Deferred: non-preamble tool-change lift paths and other
  `GCode::do_export` startup phases already aligned with upstream.

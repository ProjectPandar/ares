# Type 2 Wipe Tower Priming Outside the FanMover Window

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:4753-4780`: `GCode::_do_export` writes the initial Z travel (`m_writer.travel_to_z`), Type 2 priming lines (`m_wipe_tower->prime(*this)`), and Marlin `M300`/`M1` prompts directly to `file` before invoking `GCode::process_layers()` (`GCode.cpp:4806`).
- `OrcaSlicer/src/libslic3r/GCode.cpp:1095-1100, 11358`: `wrap_custom_gcode_for_fan_mover` brackets `change_filament_gcode` with `;_FAN_MOVER_SKIP_START` / `;_FAN_MOVER_SKIP_END` whenever `fan_speedup_time != 0 || fan_kickstart > 0`, including during `WipeTowerIntegration::prime` -> `append_tcr2` -> `set_extruder`.
- `OrcaSlicer/src/libslic3r/GCode.cpp:5220-5238`: `FanMover` is only instantiated and invoked inside `GCode::process_layers()`. Because `m_wipe_tower->prime(*this)` executes before `process_layers()`, priming G-code never enters `FanMover`: its skip markers remain verbatim and its moves/fan commands do not populate `FanMover`'s lookahead buffer.

## Rust Boundary

- `crates/ares-core/src/project_slice/gcode_emit/layers/drive.inc:106-140`: Emit `tower::Event::Initialize` (`tower_init`) with `Stage1Msg::Direct { bytes: tower_init, filter_fan: false }` before sending `Stage1Msg::BeginFanWindow`.

## Included

- Keep initial tower Z travel, Type 2 priming extrusions, and Marlin priming prompts outside the `FanMover` window so `;_FAN_MOVER_SKIP_START` / `;_FAN_MOVER_SKIP_END` and priming motion state match `GCode.cpp:4753-4780, 4806, 5220-5238`.
- Preserve `FanMover` filtering on all subsequent layer chunks (`Stage1Msg::Layer` / `EmptyLayer` / `FinishCooling`) unchanged.

## Deferred

- `FanMover` internal lookahead and fan-command rewrite semantics (`FanMover.cpp`) are untouched by this change.
- No changes to `WipeTowerIntegration::prime` geometry or Type 1 wipe tower initialization.

# Active-Filament Wipe Path Recording Guard

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:8389-8394` (`GCode::set_extruders`): enables `m_wipe.enable` whenever any active extruder enables `wipe`.
- `OrcaSlicer/src/libslic3r/GCode.cpp:8767` (`GCode::extrude_loop`), `8863` (`GCode::extrude_multi_path`), and `8893` (`GCode::extrude_path`): all three extrusion entry points guard recording `m_wipe.path` behind `if (m_wipe.enable && FILAMENT_CONFIG(wipe))`.
- `OrcaSlicer/src/libslic3r/GCode.cpp:1330,1547` (`WipeTowerIntegration::append_tcr`): on a Type 1 prime tower toolchange, `append_tcr` calls `gcodegen.retract(true, ...)` on the outgoing filament, runs the filament change G-code switching to the incoming filament, and then travels to the prime tower start position via `gcodegen.travel_to(p, erMixed, "Move to start pos")`. When the outgoing filament has `wipe = 0`, `m_wipe.path` was never recorded during its extrusions, so the post-toolchange travel sees `!m_wipe.has_path()` and emits no wipe even when the incoming filament has `wipe = 1`.
- `OrcaSlicer/src/libslic3r/GCode.cpp:1253-1255,1654-1656,1971-1973`: prime-tower departure wipe paths are populated directly from `tcr.wipe_path` / `tcr.nozzle_change_result.wipe_path` without an active-filament `wipe` guard at recording time (consumption remains gated in `GCode::_retract` at `GCode.cpp:10846`).

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/path/belt_split.rs` (`record_wipe` and multi-piece belt tail): skip mutating `state.wipe_path` and `state.path_scratch.loop_wipe` when `!state.options.wipe`.
- `crates/ares-core/src/project_slice/gcode_emit/motion/loop_paths.rs` (`emit`): guard scarf-loop and ordinary-loop `state.wipe_path` updates on `state.options.wipe`.
- `crates/ares-core/src/project_slice/gcode_emit/motion/skirt_brim.rs` (`emit_brim` and `emit_skirt`): guard brim `state.wipe_path` assignment and skirt `state.wipe_path.reverse()` on `state.options.wipe`.
- `crates/ares-core/src/project_slice/gcode_emit/motion/support.rs` (`emit_loop`): remove the temporary `previous_wipe` save/restore compatibility shell around `path::emit_with_speed` once path emission leaves `state.wipe_path` untouched when `!state.options.wipe`.

## Included and Deferred Behavior

- **Included:** Matching upstream `FILAMENT_CONFIG(wipe)` recording guards across single-path, loop, scarf-loop, skirt, brim, and support extrusion writers (joining the existing guards in `motion/perimeter/multi_path.rs` and `motion/support.rs`).
- **Deferred:** Wipe-distance clipping, `wipe_inward` geometry, retraction-before-wipe splitting, and prime-tower departure `prepare_wipe` behavior (already aligned with upstream).

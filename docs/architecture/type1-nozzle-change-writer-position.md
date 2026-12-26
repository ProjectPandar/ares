# Type 1 Wipe Tower `nozzle_change` Writer Position Boundary

## Upstream owner and Rust destination

This is a source-cited `libslic3r` `WipeTowerIntegration::append_tcr` rewrite slice, not an Ares-owned wipe-tower motion policy.

- `OrcaSlicer/src/libslic3r/GCode.cpp:1239-1257` emits the Type 1 `nozzle_change` sub-block:
  1. Moves the writer to `nozzle_change_result.start_pos` via `gcodegen.travel_to(...)` (`:1239-1240`).
  2. Emits `gcodegen.unretract()` and `transform_gcode(tcr.nozzle_change_result.gcode, ...)` (`:1250-1251`).
  3. Updates **only** `GCode::m_last_pos` via `gcodegen.set_last_pos(wipe_tower_point_to_object_point(gcodegen, transform_wt_pt(tcr.nozzle_change_result.end_pos) + plate_origin_2d))` (`:1252`), populates `gcodegen.m_wipe.path` from `nozzle_change_result.wipe_path` (`:1253-1255`), and calls `gcodegen.retract(tcr.is_tool_change, false, auto_lift_type, true)` (`:1256`).
  4. Unlike Type 1 post-toolchange exit (`GCode.cpp:1644-1645,1661`) and Type 2 exit (`GCode.cpp:1933-1934,1977`), the `nozzle_change` sub-block does **not** call `gcodegen.writer().travel_to_xy(...)` and does **not** arm `use_external_mp_once()`.
- `OrcaSlicer/src/libslic3r/GCode/WipeTower.cpp:3765-3780` emits reverse cooling travel moves and leaves `nozzle_change_result.wipe_path` empty when `filament_ramming_travel_time` / `filament_ramming_travel_time_nc > 0`.

Exact Rust destination:
- `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/emit.rs:106-111`
- `crates/ares-core/src/project_slice/gcode_emit/motion/tower.rs:153-184`

## Defect and scope

`type1/emit.rs:106` called `motion::tower::finish`, which calls `set_exit_position` and overwrites `state.x`/`state.y` (`GCodeWriter::m_pos`) with `nozzle.end` and arms `use_external_mp_once`. When `nozzle.wipe_path` is empty under `ramming_travel_time(_nc) > 0`, `retract()` skips `Wipe::wipe()` and runs `_spiral_travel_to_z` centered on `GCodeWriter::m_pos` — which upstream leaves at `nozzle.start`, whereas Ares moved to `nozzle.end`.

- **Included:** Add `motion::tower::finish_nozzle_change` to update `state.last_scaled_position` (`last_position_defined = true`, `pending_start_position = None`) and `state.wipe_path` without overwriting `state.x`/`state.y` or arming `use_external_mp_once`, and call it from `wipe_tower/type1/emit.rs:106-111`.
- **Deferred / out of scope:** Type 1 post-toolchange exit (`GCode.cpp:1644-1661`) and Type 2 exit (`GCode.cpp:1933-1977`) keep `set_exit_position` / `finish` unchanged.

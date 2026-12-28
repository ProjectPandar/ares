# Per-Slot Axis Speed and Acceleration Limits in `GCodeProcessor`

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode/GCodeProcessor.cpp:7065-7155`: `process_T` and `process_M1020` parse an optional `H<nozzle>` logical-nozzle id alongside the filament id and forward `(filament_id, nozzle_id)` to `process_filament_change(int, int)`.
- `OrcaSlicer/src/libslic3r/GCode/GCodeProcessor.cpp:7265-7293,7361,7387,7511`: when `m_nozzle_group_result` is populated (multi-nozzle export context), `resolve_target_nozzle` selects the explicit `nozzle_id` or falls back to the filament's first assigned nozzle, records `(nozzle_id, filament_id, extruder_id)` in `m_nozzle_status_recorder`, and refreshes `m_machine_config_idx = get_machine_config_idx()` at the end of `process_filament_change`.
- `OrcaSlicer/src/libslic3r/GCode/GCodeProcessor.cpp:7757-7815`:
  - `get_machine_config_idx()` returns `0` when `!m_nozzle_group_result || extruder_id < 0`, otherwise looks up the nozzle currently mounted in `extruder_id` and calls `get_config_index_base(nozzle_info->volume_type, extruder_types[extruder_id], extruder_id + 1, printer_extruder_variant, printer_extruder_id)` (`PrintConfig.cpp:798-838`).
  - `get_axis_max_feedrate(mode, axis, machine_idx)` and `get_axis_max_acceleration(mode, axis, machine_idx)` read `pos = machine_idx * 2 + mode` via `get_option_value` (`GCodeProcessor.cpp:204-208`, falling back to index `0` when `pos` is out of bounds).
- Consumers: G1 linear moves (`:5489, 5507, 5527, 5542`), G2/G3 arcs (`:5917, 5941`), and `calc_junction_acceleration` (`:7865`). By contrast, `get_axis_max_jerk_with_jd` (`:7815`) reads the 2-arg slot-`0` `get_axis_max_acceleration(mode, axis)`.
- Live firmware overrides: `process_M201` (`:6763-6766`) and `process_M203` (`:6791-6794`) overwrite every slot's mode entry (`set_all_slots`), while Klipper `process_SET_VELOCITY_LIMIT VELOCITY=` (`:6931-6932`) writes only slot `0`.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/processor/slot_limits.rs`: owns the normal-mode per-slot `feedrate` / `acceleration` vectors, `M201`/`M203` `set_all_slots` updates, Klipper `VELOCITY=` slot-0 write, and `NozzleSlotTracker` (`resolve_target_nozzle` + `NozzleStatusRecorder` + `get_config_index_base`) backed by `ProcessorConfig::nozzle_group_result` and `ProjectSettings`.
- `crates/ares-core/src/project_slice/gcode_emit/processor/envelope.rs` & `processor.rs`: retain normal-mode per-slot vectors alongside `ProcessorLimits` (keeping `ProcessorLimits` compact and `Copy`).
- `crates/ares-core/src/project_slice/gcode_emit/processor/motion.rs`, `motion/limits.rs`, `motion/klipper_config.rs`, `moves/dynamics.rs`: keep `MotionState::max_feedrate` and `MotionState::max_acceleration` synced to the active `machine_config_idx` slot for G1/G2/G3/junction planning, while `PreviewMachine` (`moves/dynamics.rs`) reads slot `0`'s axis accelerations for `get_axis_max_jerk_with_jd`.
- `crates/ares-core/src/project_slice/gcode_emit/processor/estimate/session.rs` & `filament_change.rs`: forward `H<nozzle>` from `T`/`M1020` to `NozzleSlotTracker` and refresh `MotionState`'s active slot after each filament change.

## Included and Deferred Behavior

- **Included:** Normal-mode per-slot axis max feedrate and axis max acceleration resolution on multi-nozzle exports across linear moves, G2/G3 arcs, junction acceleration, `M201`/`M203` `set_all_slots`, and Klipper `SET_VELOCITY_LIMIT VELOCITY=` slot-0 writes.
- **Deferred / Unchanged:** Stealth-mode (`offset = 1`) time estimation remains disabled upstream during export. The richer multi-nozzle change-time delay model stays unchanged; only occupancy tracking (`GCodeProcessor.cpp:7287-7290`) and `m_machine_config_idx` limit selection are ported in this slice.
- **Compatibility shell note:** Existing single-slot `[f64; 4]` arrays in `processor/envelope.rs` and `processor/motion.rs` were single-slot approximations and are now backed by per-slot storage matching `GCodeProcessor::get_axis_max_*`.

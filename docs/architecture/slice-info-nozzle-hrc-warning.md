# Sliced 3MF `slice_info.config` Nozzle Hardness Warning

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode/GCodeProcessor.cpp:3179,3186-3190,3208,3268-3272` (`GCodeProcessor::apply_config`): copies `nozzle_hrc`, `nozzle_type`, per-filament `required_nozzle_HRC` via `get_at(i)`, and 0-based `m_filament_maps` (`filament_map[i] - 1`).
- `OrcaSlicer/src/libslic3r/GCode/GCodeProcessor.cpp:8273-8305` (`GCodeProcessor::update_slice_warnings`): resolves each extruder's effective HRC (`nozzle_hrc > 0 ? nozzle_hrc : Print::get_hrc_by_nozzle_type(nozzle_type[idx])`), checks every used filament `f` (`extruder_hrc != 0 && extruder_hrc < filament_hrc`), and appends `NOZZLE_HRC_CHECKER` (`msg="the_actual_nozzle_hrc_smaller_than_the_required_nozzle_hrc"`, `level=3`, `error_code="1000C002"`).
- `OrcaSlicer/src/libslic3r/Print.cpp:4575-4606` (`Print::get_hrc_by_nozzle_type`) and `OrcaSlicer/resources/info/nozzle_info.json`: maps `hardened_steel -> 55`, `stainless_steel -> 20`, `tungsten_carbide -> 85`, `brass -> 2`, `undefine -> 0`.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:8941-8943`: serializes `plate_data->warnings` in emission order (after `1000C001` bed-temperature warning and before `10018003`/`1000C003` traditional-timelapse warnings).

## Ares Destination Boundary

- `crates/ares-core/src/gcode_processor.rs`: add `pub nozzle_hrc_too_low: bool` to `GCodeProcessorResult`.
- `crates/ares-core/src/project_slice/gcode_emit/processor/exclusion_volume_result.rs`: initialize `nozzle_hrc_too_low: false` in `Default`.
- `crates/ares-core/src/project_slice/gcode_emit/processor/estimate/commands.rs`: compute `nozzle_hrc_too_low` from `total_volumes_per_extruder` and `ProjectSettings` following `GCodeProcessor.cpp:8273-8305` and `Print.cpp:4575-4606`.
- `crates/ares-core/src/project_slice/gcode_emit/processor/estimate.rs` and `crates/ares-core/src/project_slice/gcode_emit/processor.rs`: apply processor slice warnings through `Estimate::apply_to_result` (keeping `processor.rs` well under 400 LOC).
- `crates/ares-core/src/project/export/xml/slice_info.rs`: emit `<warning msg="the_actual_nozzle_hrc_smaller_than_the_required_nozzle_hrc" level="3" error_code ="1000C002"  />` immediately after `1000C001` and before `10018003`/`1000C003`.

## Included & Deferred Behavior

- **Included:** `1000C002` warning computation across single- and multi-extruder plates, scalar `nozzle_hrc` override (`> 0`), per-extruder `nozzle_type` lookup (`brass`, `stainless_steel`, `hardened_steel`, `tungsten_carbide`, `undefine`, `nil`), `required_nozzle_HRC` `get_at` fallback, and emission ordering alongside `1000C001` and timelapse warnings.
- **Deferred:** GUI-only hardness checks (`CalibUtils.cpp`, `SyncAmsInfoDialog.cpp`, `SelectMachine.cpp`) and loading an external runtime `nozzle_info.json` override outside the upstream defaults.

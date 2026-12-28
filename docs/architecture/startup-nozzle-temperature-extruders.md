# Startup Nozzle Temperature Extruder Set

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:4383-4387,4464-4466,5581-5616` (`GCode::_print_first_layer_extruder_temperatures`): when `machine_start_gcode` does not already control extruder temperatures and `single_extruder_multi_material` is disabled, OrcaSlicer iterates `print.extruders()` and emits an initial-layer temperature command (`M104`/`M109`/`G10`) for every active extruder with a positive `nozzle_temperature_initial_layer`.
- `OrcaSlicer/src/libslic3r/Print.cpp:730-805`, `Print.hpp:1125` (`Print::extruders(bool conside_custom_gcode = false)`): collects the sorted, deduplicated union of:
  1. `Print::object_extruders()`,
  2. `Print::support_material_extruders()` (`support_filament` and `support_interface_filament` for objects with support or raft enabled), and
  3. `Print::append_wipe_tower_extruder()` (explicit `wipe_tower_filament` when a prime tower is active and more than one extruder is already present).
- `OrcaSlicer/src/libslic3r/GCode.cpp:4493` (`DoExport::init_ooze_prevention`): initializes `m_ooze_prevention.enable` *after* both startup calls (`:4386` and `:4465`), so initial startup commands emit full initial-layer temperatures without standby deltas. Only subsequent `printing_by_object_gcode` calls (`:4701`) run after `init_ooze_prevention` and apply standby temperatures.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/machine/temperature.rs` (`append_nozzle_temperatures`): replace its object-only `used_filaments` helper with the existing `Print::extruders(false)` collector in `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/collect.rs` (`print_extruders`).

## Included and Deferred Upstream Behavior

- **Included**: emitting startup `M104`/`M109`/`G10` commands on multi-extruder (`single_extruder_multi_material == false`) prints for all extruders returned by `Print::extruders(false)`, including dedicated `support_filament`, `support_interface_filament`, and explicit `wipe_tower_filament` slots.
- **Deferred**: `Print::extruders(true)` custom-G-code tool-change extruders (`Print.cpp:778-779`), which `_print_first_layer_extruder_temperatures` does not request (it invokes `print.extruders()` with default `false`).

## Compatibility Shell Status

`machine/temperature.rs::used_filaments` was a narrow local helper calling only `collect_project_object_extruders`. Removing it in favor of `tool_ordering::print_extruders` aligns the startup temperature loop directly with `Print::extruders(false)`.

# `machine_start_gcode` Placeholder Scope Parity

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:4380`: `GCode::process_layers()` renders `machine_start_gcode` via `this->placeholder_parser_process("machine_start_gcode", print.config().machine_start_gcode.value, initial_extruder_id)` with no extra `DynamicConfig*` override.
- `OrcaSlicer/src/libslic3r/GCode.cpp:1284-1288,11221-11224`: `next_extruder` and `next_hotend` are inserted only into per-toolchange `DynamicConfig` scopes (`change_filament_gcode`), never into the base `PlaceholderParser` config used by `machine_start_gcode`.
- `OrcaSlicer/src/libslic3r/GCode.cpp:1196,1369,1604,4430,4856,6112,6226,6568,6697,7431`: `max_layer_z` is inserted only into post-start hook scopes (`filament_start_gcode`, `before_layer_change_gcode`, `layer_change_gcode`, `time_lapse_gcode`, `printing_by_object_gcode`, `machine_end_gcode`, and toolchange hooks), never into `machine_start_gcode`.
- `OrcaSlicer/src/libslic3r/PlaceholderParser.cpp:1726-1770`: referencing an undefined placeholder in `machine_start_gcode` aborts G-code generation with `Parsing error at line N: Variable does not exist` (`exit 156`).

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/machine/start_config.rs`: remove the three out-of-scope insertions (`next_extruder`, `next_hotend`, `max_layer_z`) from `self_start_config()` so `machine_start_gcode` observes the exact upstream base placeholder set.

## Included vs Deferred Behavior

- **Included**:
  - Removing `next_extruder`, `next_hotend`, and `max_layer_z` from `self_start_config()` so `machine_start_gcode` matches Native OrcaSlicer 2.5.0 (`rc=156`, exact `Variable does not exist` diagnostic, and `result.json`) while post-start hooks (`machine_end_gcode`, `filament_start_gcode`, `layer_change_gcode`, `printing_by_object_gcode`, `change_filament_gcode`) retain their upstream per-hook scopes unchanged.
- **Deferred**:
  - None within `machine_start_gcode` scope parity; unrelated `PlaceholderParser` syntax-error formatting differences are tracked separately.

## Temporary Compatibility Shell Replacement

Removes the temporary placeholder stubs (`next_extruder = 0`, `next_hotend = -1`, and first-object summed `max_layer_z`) from `crates/ares-core/src/project_slice/gcode_emit/machine/start_config.rs:33-43` so `self_start_config` matches `GCode.cpp:4380`.

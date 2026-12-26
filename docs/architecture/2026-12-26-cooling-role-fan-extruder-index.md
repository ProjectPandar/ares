# CoolingBuffer Role Fan Speed Extruder Indexing

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:2184, 9936-9968`: `FILAMENT_CONFIG(OPT)` expands to `m_config.OPT.get_at(get_filament_config_index(m_writer.filament()->id()))`. `apply_role_based_fan_speed` reads `FILAMENT_CONFIG(support_material_interface_fan_speed)` and `FILAMENT_CONFIG(ironing_fan_speed)` only to decide whether to emit speedless boolean markers `;_SUPP_INTERFACE_FAN_{START,END}\n` and `;_IRONING_FAN_{START,END}\n`.
- `OrcaSlicer/src/libslic3r/GCode/CoolingBuffer.cpp:766, 783, 845-846, 860-861, 869-874, 913-923, 945-965, 1086-1091`: Inside `CoolingBuffer::apply_layer_cooldown` (`change_extruder_set_fan`), `EXTRUDER_CONFIG(OPT)` indexes by the logical filament ID `m_current_extruder` (`m_config.OPT.get_at(m_current_extruder)`), not `config_index`. `supp_interface_fan_speed`, `supp_interface_fan_control`, `ironing_fan_speed`, and `ironing_fan_control` are recomputed from `m_current_extruder` at layer entry and on every mid-layer `TYPE_SET_TOOL` without clearing active `fan_speed_change_requests`.
- `OrcaSlicer/src/libslic3r/GCode/CoolingBuffer.cpp:950-954, 1063`: An inactive `TYPE_SUPPORT_INTERFACE_FAN_END` falls through as a verbatim `;_SUPP_INTERFACE_FAN_END\n` line, whereas `TYPE_IRONING_FAN_END` is always consumed (`CoolingBuffer.cpp:960-964`).

## Rust Boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/options.rs`, `crates/ares-core/src/project_slice/gcode_emit/motion/options/build/fields/assemble.rs`, and `crates/ares-core/src/project_slice/gcode_emit/motion/fan.rs`: Replace the embedded-speed `Option<u8>` fields with `fi`-gated booleans (`support_interface_fan_enabled` and `ironing_fan_enabled`) matching `GCode.cpp:9961-9967`, and emit speedless `DeferredRoleFan::{SupportInterface(bool), Ironing(bool)}` markers.
- `crates/ares-core/src/project_slice/gcode_emit/cooling.rs`, `cooling/initialize.rs`, `cooling/bridge_requests.rs`, and `cooling/role_fans.rs`: Store per-extruder (`0..filament_count`, indexed by `m_current_extruder`) `support_interface: Option<u8>` and `ironing: Option<u8>` speeds alongside `overhang` and `internal_bridge`, refresh controls and speeds on `change_tool`, and resolve `SupportInterface` and `Ironing` markers through the unified four-role request state machine in `CoolingBuffer.cpp:1081-1098` priority order.

## Included

- Reordered `filament_self_index` where `config_index != m_current_extruder` for both `ironing_fan_speed` and `support_material_interface_fan_speed`, including all-positive speeds, `config_index >= 0` with logical `-1` (marker emitted by `GCode` and ignored by `CoolingBuffer`), `config_index < 0` with logical `>= 0` (marker omitted by `GCode`), multi-filament mid-layer toolchanges, and inactive `SUPPORT_INTERFACE_END` passthrough.

## Deferred

- `OrcaSlicer/src/libslic3r/GCode.cpp:10953-10955` (`PlaceholderParser` custom G-code variable lookup for cooling options) remains outside `CoolingBuffer` role-fan handling.

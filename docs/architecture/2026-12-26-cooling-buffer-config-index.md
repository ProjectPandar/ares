# CoolingBuffer Per-Variant Filament Config Index

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/GCode/CoolingBuffer.cpp:766-772, 808`: `CoolingBuffer::apply_layer_cooldown` (`change_extruder_set_fan`) resolves `const size_t config_index = m_gcodegen.get_filament_config_index(m_current_extruder, layer_id)` and indexes `fan_min_speed`, `fan_max_speed`, and `additional_cooling_fan_speed` by `config_index`, while keeping `reduce_fan_stop_start_freq`, `close_fan_the_first_x_layers`, `full_fan_speed_layer`, `initial_layer_fan_speed`, `slow_down_layer_time`, `fan_cooling_layer_time`, and role fan options (`overhang_fan_speed`, `internal_bridge_fan_speed`, `support_material_interface_fan_speed`, `ironing_fan_speed`) indexed by raw `m_current_extruder` (`EXTRUDER_CONFIG`).
- `OrcaSlicer/src/libslic3r/GCode.cpp:5077-5081`: `GCode::get_filament_config_index` forwards to `Print::get_filament_config_indx(filament_id, layer_id)`.
- `OrcaSlicer/src/libslic3r/Print.cpp:5074-5153`: `Print::update_filament_self_index_cache` normalizes `filament_self_index` to `filament_extruder_variant.size()` (padding missing tail entries with `1` and clamping `<= 0` to `1`), and `Print::get_config_index` resolves the variant column via `get_config_index_base` (`PrintConfig.cpp:833-838`) whenever a nozzle grouping result is published (including static single-nozzle multi-filament prints).

## Rust Boundary

- `crates/ares-core/src/project_slice/gcode_emit/cooling/initialize.rs:92-131, 204-213`: When `writer.layered_group` is `None` (static nozzle assignment, where `traversal.resolved.process_nozzle_assignments` is still published), `CoolingState::from_traversal` previously indexed `fan_min_speed`, `fan_max_speed`, and `additional_cooling_fan_speed` by raw `index` instead of `traversal.resolved.filament_config_index(index)`. Resolve `config_index = traversal.resolved.filament_config_index(index)` for those three variant-indexed options while leaving all `EXTRUDER_CONFIG` fields indexed by raw `index`.
- `crates/ares-core/src/project/effective_config/nozzle.rs:32-43` and `crates/ares-core/src/options/project_variants/nozzle.rs:45-88`: Existing `filament_config_index` / `filament_config_index_in` already implement `Print.cpp:5074-5153` (identity fallback when no assignment is published; `1`-padded and `<= 0 -> 1` clamped `filament_self_index` matching against `filament_extruder_variant`).
- `crates/ares-core/src/project_slice/gcode_emit/cooling.rs:324-346`: Dynamic per-layer lookup via `VariantFanLookup` (`writer.layered_group.is_some()`) continues to take precedence when active and falls back to the `config_index`-initialized `part_fan_ramp` and `additional_fan_speed` otherwise.

## Included

- Static single-extruder and multi-extruder multi-filament cooling when `filament_self_index` is absent, repeated (`["1", "1"]`), reordered (`["2", "1"]`), or contains non-positive entries (`["2", "0"]`), with `auxiliary_fan` both enabled and disabled, including mid-layer toolchanges.

## Deferred

- `OrcaSlicer/src/libslic3r/GCode.cpp:10953-10955` (`PlaceholderParser` `remap_by_filament` for `[fan_min_speed]`, `[fan_max_speed]`, and `[additional_cooling_fan_speed]` in custom G-code templates) is outside `CoolingBuffer` and deferred to placeholder-parser parity work.

# Separate Type-1 Wipe Tower PETG Switcher Offset From Interface Feature Gate

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/GCode/WipeTower.hpp:402-404` (`WipeTower::FilamentParameters`): defines `filament_tower_interface_pre_extrusion_dist`, `filament_tower_interface_pre_extrusion_length`, and `filament_petg_pre_extrusion_offset_dist` as distinct fields.
- `OrcaSlicer/src/libslic3r/GCode/WipeTower.cpp:2210-2219` (`WipeTower::set_extruder`): populates `filament_petg_pre_extrusion_offset_dist` unconditionally from `config.filament_tower_interface_pre_extrusion_dist.get_at(idx)`, while gating `filament_tower_interface_pre_extrusion_dist` and `filament_tower_interface_pre_extrusion_length` on `m_enable_tower_interface_features` (zeroing only the interface fields when disabled).
- `OrcaSlicer/src/libslic3r/GCode/WipeTower.cpp:2267-2285` (`WipeTower::get_toolchange_start_pos`): selects `filament_petg_pre_extrusion_offset_dist` when `is_petg_pre_extrusion` (`!is_contact_pre_extrusion && is_petg_filament(m_current_tool) && m_has_filament_switcher`) and `filament_tower_interface_pre_extrusion_dist` when `is_contact_pre_extrusion`, clamping the shifted X coordinate to the printable bed extent.
- `OrcaSlicer/src/libslic3r/GCode/WipeTower.cpp:4187-4200` (`WipeTower::finish_layer`): empty-grid contact blocks use `filament_tower_interface_pre_extrusion_dist` only when `m_enable_tower_interface_features` is enabled.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/filament.rs`: add unconditional `petg_offset_distance: f32` alongside `enable_tower_interface_features`-gated `interface_distance: f32` and `interface_length: f32`.
- `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/generator.rs`: accept an explicit `distance: f32` in `Generator::offset_entry_x` instead of always reading `interface_distance`.
- `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/tool_change.rs`: pass `petg_offset_distance` for `!interface && material == "PETG" && self.has_filament_switcher` and `interface_distance` for contact tool changes.
- `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/finish_block.rs`: pass `filament.interface_distance` for contact empty-grid blocks.

## Included

- Preserving outward X toolchange entry offsets (and bed-edge clamping) for Type-1 PETG prints with `has_filament_switcher = 1` when `enable_tower_interface_features = 0`.
- Keeping contact empty-grid and contact tool-change offsets gated by `enable_tower_interface_features`.
- Leaving non-PETG, switcher-disabled, and Type-2 wipe tower streams byte-identical.

## Deferred

- Type-1 contact pre-extrusion extra unretract length (`GCode.cpp:1563-1573`), tracked in a separate slice on `wipe_tower/type1/emit.rs`.
- Upstream uninitialized `Vec3f gcode_last_pos` in `GCode.cpp:1521-1524` when `change_filament_gcode` omits X/Y coordinates (nondeterministic in native OrcaSlicer).

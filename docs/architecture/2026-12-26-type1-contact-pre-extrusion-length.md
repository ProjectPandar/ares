# Emit Type-1 Contact Pre-Extrusion Length On Toolchange Unretract

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:1563-1573` (`GCode::process_wipe_tower_toolchange_result`): computes `extra_unretract` for the post-toolchange approach onto a Type-1 wipe tower:
  - when `is_contact_pre_extrusion` (`tcr.is_contact && gcodegen.m_config.enable_tower_interface_features`), sets `extra_unretract = gcodegen.m_config.filament_tower_interface_pre_extrusion_length.get_at(tcr.new_tool)`,
  - otherwise, when `is_petg_pre_extrusion` (`filament_type == "PETG" && has_filament_switcher`), sets `extra_unretract = 2.f`,
  - and calls `(extra_unretract > 0.f) ? gcodegen.unretract(extra_unretract) : gcodegen.unretract()`.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/emit.rs` (`append`): handle the `if contact` branch before the `else if` PETG-switcher branch, reading `filament_tower_interface_pre_extrusion_length` via `vector_at::float_def` (cast to `f32` and clamped to `> 0.0` matching `extra_unretract > 0.f`) before calling `motion::tower::type1_unretract`.

## Included

- Applying `filament_tower_interface_pre_extrusion_length` to Type-1 contact tool-change unretract for both non-PETG and PETG+switcher filaments when `enable_tower_interface_features = 1`.
- Preserving `extra_unretract = 0.0` (no PETG 2 mm addition) on contact layers when `filament_tower_interface_pre_extrusion_length = 0`, matching upstream's `if (is_contact_pre_extrusion) ... else if (is_petg_pre_extrusion) ...` precedence.
- Leaving non-contact tool changes and `enable_tower_interface_features = 0` streams byte-identical.

## Deferred

- Type-2 wipe tower (`WipeTower2.cpp:1423-1429`), which already applies `tower_interface_pre_extrusion_length` in `wipe_tower/tool_change.rs`.

# Type 1 Wipe Tower Contact-Layer Entry Ironing Guard

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/GCode/WipeTower.hpp:597`: `bool m_contact_ironing = false;` (constant default; never enabled anywhere in `libslic3r`).
- `OrcaSlicer/src/libslic3r/GCode/WipeTower.cpp:4255-4261` (`WipeTower::toolchange_Wipe`): initializes `should_flat_ironging = m_flat_ironing` and `should_line_ironing = true`, then unconditionally sets both to `false` whenever `!m_contact_ironing && solid_tool_toolchange` (regardless of `m_enable_tower_interface_features`).
- `OrcaSlicer/src/libslic3r/GCode/WipeTower.cpp:4354-4399`: only emits the 3 mm entry ironing and retract/unretract sequence on the first wipe pass (`i == 0 && m_use_gap_wall`) when `should_line_ironing` is `true`, and runs spiral flat ironing inside it only when `should_flat_ironging` is `true`.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/wipe.rs` (`Generator::wipe`): gate both `ironing` (`should_flat_ironging`) and the `index == 0` call to `entry(...)` (`should_line_ironing`) strictly on `!solid` rather than `(!solid || !config.enable_tower_interface_features.0)`.

## Included

- Suppressing Type 1 wipe tower first-line entry ironing and retract/unretract moves on contact layers (`solid == true`, `; CP_TOOLCHANGE_WIPE CT1 ...`) regardless of `enable_tower_interface_features` and `prime_tower_flat_ironing`.
- Keeping non-contact (`solid == false`) layers with `prime_tower_skip_points` enabled byte-identical.

## Deferred

- Type 2 wipe tower (`WipeTower2.cpp`), which does not share the Type 1 `m_contact_ironing` entry path.

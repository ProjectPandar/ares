//! Multimaterial page (`Tab.cpp:6861-6954`).

use super::super::print_toggle::Toggle;

pub(super) fn run(t: &mut Toggle<'_>) {
    let is_bbl = t.facts.is_bbl_printer;
    let is_belt = t.boolean("belt_printer");
    let supports_wipe_tower_2 = !is_bbl && t.enum_is("wipe_tower_type", "type2");
    let semm = t.boolean("single_extruder_multi_material");
    let extruder_count = match t.config.option("nozzle_diameter") {
        crate::project_slice::gcode_emit::wipe_tower_estimate::config::ConfigValue::Floats(
            values,
        ) => values.len().max(1),
        _ => 1,
    };
    let is_imex = t.boolean("is_imex");
    t.line(
        "enable_belt_purge_tower",
        is_belt,
        -1,
        "Enable belt printer mode to use the belt purge tower.",
    );
    t.line(
        "wipe_tower_type",
        !is_bbl && !is_belt,
        -1,
        "Wipe tower type selection is unavailable for Bambu Lab printers and belt printers.",
    );
    for key in [
        "enable_filament_ramming",
        "cooling_tube_retraction",
        "cooling_tube_length",
        "parking_pos_retraction",
        "extra_loading_move",
        "high_current_on_filament_swap",
    ] {
        t.field(
            key,
            supports_wipe_tower_2,
            -1,
            "Select wipe tower Type 2 on a non-Bambu printer to use this setting.",
        );
    }
    t.field(
        "extruders_count",
        !semm,
        -1,
        "Extruder count cannot be edited in single extruder multimaterial mode.",
    );
    t.field(
        "manual_filament_change",
        semm,
        -1,
        "Enable single extruder multimaterial mode to use manual filament changes.",
    );
    t.field(
        "purge_in_prime_tower",
        semm && supports_wipe_tower_2,
        -1,
        "Enable single extruder multimaterial mode with wipe tower Type 2 on a non-Bambu printer to use this setting.",
    );
    for key in [
        "imex_gantry_count",
        "imex_tools_per_gantry",
        "imex_nozzle_clearance_x",
        "imex_nozzle_clearance_y",
        "imex_carriage_margin",
        "imex_tool_layout",
        "imex_viz_theme",
        "imex_firmware_managed_zones",
    ] {
        t.field(
            key,
            is_imex,
            -1,
            "Enable IDEX/IQEX printer mode to use this setting.",
        );
    }
    let tool_change = !semm && supports_wipe_tower_2 && extruder_count > 1;
    let tower_change_reason = "Use multiple extruders with wipe tower Type 2 on a non-Bambu printer and disable single extruder multimaterial mode.";
    t.field(
        "tool_change_on_wipe_tower",
        tool_change,
        -1,
        tower_change_reason,
    );
    t.field(
        "wait_for_temp_on_wipe_tower",
        tool_change,
        -1,
        tower_change_reason,
    );
}

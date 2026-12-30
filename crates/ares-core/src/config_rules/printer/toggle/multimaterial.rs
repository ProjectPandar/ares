use crate::config_rules::printer::value;

use super::Toggle;

const WIPE_TOWER_TYPE2: &str =
    "Select wipe tower Type 2 on a non-Bambu printer to use this setting.";
const IMEX: &str = "Enable IDEX/IQEX printer mode to use this setting.";
const TOOLCHANGE_TOWER: &str = "Use multiple extruders with wipe tower Type 2 on a non-Bambu printer and disable single extruder multimaterial mode.";

pub(super) fn run(t: &mut Toggle<'_>) {
    let is_bbl = t.is_bbl();
    let is_belt = t.bool("belt_printer", 0);
    t.line(
        "enable_belt_purge_tower",
        is_belt,
        -1,
        "Enable belt printer mode to use the belt purge tower.",
    );
    let wipe_tower_type = t.enum_text("wipe_tower_type");
    let supports_wipe_tower_2 = !is_bbl && wipe_tower_type == "type2";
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
        t.field(key, supports_wipe_tower_2, -1, WIPE_TOWER_TYPE2);
    }
    let semm = t.bool("single_extruder_multi_material", 0);
    if !semm && t.bool("manual_filament_change", 0) {
        t.reload_silent(|config| {
            value::set_token(config, "manual_filament_change", "0");
        });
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
    let is_imex = t.bool("is_imex", 0);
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
        t.field(key, is_imex, -1, IMEX);
    }
    if is_imex {
        let gantry_count = t.int("imex_gantry_count", 0).max(1);
        let layout = t.enum_text("imex_tool_layout");
        if gantry_count == 1 && (layout == "rear-left" || layout == "rear-right") {
            let normalized = if layout == "rear-left" {
                "front-left"
            } else {
                "front-right"
            };
            t.reload_silent(|config| {
                value::set_token(config, "imex_tool_layout", normalized);
            });
        }
    }
    let many_extruders = t.extruder_count() > 1;
    let toolchange_enabled = !semm && supports_wipe_tower_2 && many_extruders;
    for key in ["tool_change_on_wipe_tower", "wait_for_temp_on_wipe_tower"] {
        t.field(key, toolchange_enabled, -1, TOOLCHANGE_TOWER);
    }
}

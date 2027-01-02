//! Extruder pages (`Tab.cpp:6956-7060`), evaluated for the active extruder's
//! variant index.

use super::super::print_toggle::Toggle;

pub(super) fn run(t: &mut Toggle<'_>) {
    let extruder_count = match t.config.option("nozzle_diameter") {
        crate::project_slice::gcode_emit::wipe_tower_estimate::config::ConfigValue::Floats(
            values,
        ) => values.len().max(1),
        _ => 1,
    };
    let variant = t.variant_index().max(0);
    let use_firmware_retraction = t.boolean("use_firmware_retraction");
    let have_retract_length = t.float_at("retraction_length", variant) > 0.0;
    let retraction = have_retract_length || use_firmware_retraction;
    let geometry_reason =
        "The extruder printable area and height are fixed by the printer profile.";
    let dual_reason = "This setting is shown for printers with exactly two extruders.";
    t.field("extruder_printable_area", false, 0, geometry_reason);
    t.line(
        "extruder_printable_area",
        extruder_count == 2,
        0,
        dual_reason,
    );
    t.line(
        "extruder_bed_exclude_volumes",
        extruder_count > 1 && t.enum_is("bed_exclude_volume_mode", "per_extruder"),
        0,
        "Select per-extruder collision volumes on a printer with multiple extruders to edit this setting.",
    );
    t.field("extruder_printable_height", false, 0, geometry_reason);
    t.line(
        "extruder_printable_height",
        extruder_count == 2,
        0,
        dual_reason,
    );
    retraction_options(t, variant, retraction, use_firmware_retraction);
    material_change(t, variant, use_firmware_retraction);
    travel_slope(t, variant);
}

fn retraction_options(
    t: &mut Toggle<'_>,
    variant: i32,
    retraction: bool,
    use_firmware_retraction: bool,
) {
    let z_hop = t.float_at("z_hop", variant);
    let wipe = retraction && t.bool_at("wipe", variant);
    let retraction_reason =
        "Set retraction length above zero or enable firmware retraction to use this setting.";
    t.field(
        "retraction_minimum_travel",
        retraction,
        0,
        retraction_reason,
    );
    for key in ["z_hop", "retract_when_changing_layer"] {
        t.field(key, retraction, 0, retraction_reason);
    }
    let lift_reason = "Enable retraction and set Z hop above zero to use this setting.";
    for key in [
        "retract_lift_above",
        "retract_lift_below",
        "retract_lift_enforce",
    ] {
        t.field(key, retraction && z_hop > 0.0, 0, lift_reason);
    }
    let non_firmware_reason =
        "Set retraction length above zero and disable firmware retraction to edit this setting.";
    for key in [
        "retraction_speed",
        "deretraction_speed",
        "retract_before_wipe",
        "retract_after_wipe",
        "retract_restart_extra",
        "wipe_distance",
    ] {
        t.field(
            key,
            retraction && !use_firmware_retraction,
            0,
            non_firmware_reason,
        );
    }
    let retract_before_wipe = t.float_at("retract_before_wipe", variant);
    let retract_after_wipe = t.float_at("retract_after_wipe", variant);
    t.field(
        "retract_before_wipe",
        wipe && (retract_after_wipe - 100.0).abs() >= crate::calibration::EPSILON,
        0,
        "Enable retraction and wiping, and set retract after wipe below 100% to edit retract before wipe.",
    );
    t.field(
        "retract_after_wipe",
        wipe && (retract_before_wipe - 100.0).abs() >= crate::calibration::EPSILON,
        0,
        "Enable retraction and wiping, and set retract before wipe below 100% to edit retract after wipe.",
    );
    t.field(
        "wipe_distance",
        wipe,
        0,
        "Enable retraction and wiping to edit wipe distance.",
    );
}

fn material_change(t: &mut Toggle<'_>, variant: i32, use_firmware_retraction: bool) {
    t.field(
        "retract_length_toolchange",
        true,
        0,
        "This setting requires multiple extruders.",
    );
    let toolchange_retraction = t.float_at("retract_length_toolchange", variant) > 0.0;
    t.field(
        "retract_restart_extra_toolchange",
        toolchange_retraction,
        0,
        "Use multiple extruders and set tool change retraction length above zero to edit this setting.",
    );
    t.field(
        "long_retractions_when_cut",
        !use_firmware_retraction && t.int("enable_long_retraction_when_cut") != 0,
        0,
        "Disable firmware retraction and allow long retraction when cutting to use this setting.",
    );
    t.line(
        "retraction_distances_when_cut",
        t.bool_at("long_retractions_when_cut", variant),
        0,
        "Enable long retraction when cutting to edit the retraction distance.",
    );
}

fn travel_slope(t: &mut Toggle<'_>, variant: i32) {
    let token = t.token("z_hop_types");
    let z_hop_type = token
        .split(',')
        .nth(variant as usize)
        .or_else(|| token.split(',').next())
        .unwrap_or("")
        .trim();
    t.field(
        "travel_slope",
        z_hop_type != "Normal Lift",
        0,
        "Select a Z hop type other than Normal to edit travel slope.",
    );
}

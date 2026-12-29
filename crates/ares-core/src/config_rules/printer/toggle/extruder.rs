use crate::config_rules::DialogAnswer;

use super::Toggle;

const RETRACT_LENGTH_FIRMWARE: &str =
    "Retraction length is controlled by the firmware while firmware retraction is enabled.";
const RETRACTION: &str =
    "Set retraction length above zero or enable firmware retraction to use this setting.";
const Z_HOP: &str = "Enable retraction and set Z hop above zero to use this setting.";
const NOT_FIRMWARE: &str =
    "Set retraction length above zero and disable firmware retraction to edit this setting.";
const BEFORE_WIPE: &str = "Enable retraction and wiping, and set retract after wipe below 100% to edit retract before wipe.";
const AFTER_WIPE: &str = "Enable retraction and wiping, and set retract before wipe below 100% to edit retract after wipe.";
const FIRMWARE_QUESTION: &str = "The Retract before wipe option could be only 100% when using the Firmware Retraction mode.\n\nShall I set it to 100% in order to enable Firmware Retraction?";
const WIPE_DISTANCE: &str = "Enable retraction and wiping to edit wipe distance.";
const MULTIPLE_EXTRUDERS: &str = "This setting requires multiple extruders.";
const TOOLCHANGE_RETRACTION: &str =
    "Use multiple extruders and set tool change retraction length above zero to edit this setting.";
const LONG_RETRACTION: &str =
    "Disable firmware retraction and allow long retraction when cutting to use this setting.";
const LONG_RETRACTION_DISTANCE: &str =
    "Enable long retraction when cutting to edit the retraction distance.";
const TRAVEL_SLOPE: &str = "Select a Z hop type other than Normal to edit travel slope.";

fn is_approx(value: f64, test: f64) -> bool {
    (value - test).abs() < 1e-4
}

pub(super) fn run(t: &mut Toggle<'_>) {
    let count = t.extruder_count();
    if count == 0 {
        return;
    }
    let i = 0;
    let variant = t.variant_index();
    let use_firmware = t.bool("use_firmware_retraction", 0);
    let retract_length = t.float("retraction_length", variant);
    let have_retract_length = retract_length > 0.0;
    let retraction = have_retract_length || use_firmware;
    let printable_geometry =
        "The extruder printable area and height are fixed by the printer profile.";
    let dual = "This setting is shown for printers with exactly two extruders.";
    t.field("extruder_printable_area", false, i, printable_geometry);
    t.line("extruder_printable_area", count == 2, i, dual);
    let exclusion_mode = t.enum_text("bed_exclude_volume_mode");
    t.line(
        "extruder_bed_exclude_volumes",
        count > 1 && exclusion_mode == "per_extruder",
        i,
        "Select per-extruder collision volumes on a printer with multiple extruders to edit this setting.",
    );
    t.field("extruder_printable_height", false, i, printable_geometry);
    t.line("extruder_printable_height", count == 2, i, dual);
    t.field("retract_length", !use_firmware, i, RETRACT_LENGTH_FIRMWARE);
    t.field("retraction_minimum_travel", retraction, i, RETRACTION);
    for key in ["z_hop", "retract_when_changing_layer"] {
        t.field(key, retraction, i, RETRACTION);
    }
    let z_hop = t.float("z_hop", variant);
    for key in [
        "retract_lift_above",
        "retract_lift_below",
        "retract_lift_enforce",
    ] {
        t.field(key, retraction && z_hop > 0.0, i, Z_HOP);
    }
    for key in [
        "retraction_speed",
        "deretraction_speed",
        "retract_before_wipe",
        "retract_after_wipe",
        "retract_length",
        "retract_restart_extra",
        "wipe_distance",
    ] {
        t.field(key, retraction && !use_firmware, i, NOT_FIRMWARE);
    }
    let wipe = retraction && t.bool("wipe", variant);
    let before = t.float("retract_before_wipe", variant);
    let after = t.float("retract_after_wipe", variant);
    t.field(
        "retract_before_wipe",
        wipe && !is_approx(after, 100.0),
        i,
        BEFORE_WIPE,
    );
    t.field(
        "retract_after_wipe",
        wipe && !is_approx(before, 100.0),
        i,
        AFTER_WIPE,
    );
    if use_firmware && wipe && before < 100.0 {
        let answer = t.ask_firmware(FIRMWARE_QUESTION);
        t.reload_after_message(|config| {
            if answer == DialogAnswer::Yes {
                let wipe_len = super::value::bool_vector(config, "wipe").len().max(1);
                let before_len = super::value::float_vector(config, "retract_before_wipe")
                    .len()
                    .max(1);
                super::value::set_bools(config, "wipe", &vec![false; wipe_len]);
                super::value::set_floats(config, "retract_before_wipe", &vec![100.0; before_len]);
            } else {
                super::value::set_token(config, "use_firmware_retraction", "0");
            }
        });
    }
    t.field("wipe_distance", wipe, i, WIPE_DISTANCE);
    t.field("retract_length_toolchange", true, i, MULTIPLE_EXTRUDERS);
    let toolchange_retraction = t.float("retract_length_toolchange", variant) > 0.0;
    t.field(
        "retract_restart_extra_toolchange",
        toolchange_retraction,
        i,
        TOOLCHANGE_RETRACTION,
    );
    t.field(
        "long_retractions_when_cut",
        !use_firmware && t.int("enable_long_retraction_when_cut", 0) != 0,
        i,
        LONG_RETRACTION,
    );
    t.line(
        "retraction_distances_when_cut",
        t.bool("long_retractions_when_cut", variant),
        i,
        LONG_RETRACTION_DISTANCE,
    );
    t.field(
        "travel_slope",
        t.enum_at_index("z_hop_types", variant) != "Normal Lift",
        i,
        TRAVEL_SLOPE,
    );
}

use super::Toggle;
use crate::option_definition;

pub(super) fn run(t: &mut Toggle<'_>) {
    let variant_index = t.variant_index();
    let have_default_acceleration = t.float_at("default_acceleration", variant_index) > 0.0;
    for key in [
        "outer_wall_acceleration",
        "inner_wall_acceleration",
        "initial_layer_acceleration",
        "initial_layer_travel_acceleration",
        "top_surface_acceleration",
        "travel_acceleration",
        "bridge_acceleration",
        "sparse_infill_acceleration",
        "internal_solid_infill_acceleration",
    ] {
        t.field(
            key,
            have_default_acceleration,
            variant_index,
            "Set default acceleration above zero to edit acceleration for individual extrusion roles.",
        );
    }

    let machine_supports_junction_deviation =
        t.is_marlin_firmware() && t.facts.printer.machine_max_junction_deviation > 0.0;
    t.line(
        "default_junction_deviation",
        t.is_marlin_firmware(),
        variant_index,
        "This setting requires the Marlin firmware G-code flavor.",
    );
    let jerk_keys = [
        "outer_wall_jerk",
        "inner_wall_jerk",
        "initial_layer_jerk",
        "initial_layer_travel_jerk",
        "top_surface_jerk",
        "travel_jerk",
        "infill_jerk",
    ];
    if machine_supports_junction_deviation {
        t.field("default_junction_deviation", true, variant_index, "");
        let reason = "Jerk settings are unavailable while the printer uses junction deviation.";
        t.field("default_jerk", false, variant_index, reason);
        for key in jerk_keys {
            t.line(key, false, variant_index, reason);
        }
    } else {
        t.field(
            "default_junction_deviation",
            false,
            variant_index,
            "Set the printer junction deviation limit above zero with the Marlin firmware G-code flavor to edit this setting.",
        );
        t.field("default_jerk", true, variant_index, "");
        let have_default_jerk = option_definition("default_jerk").is_some()
            && t.float_at("default_jerk", variant_index) > 0.0;
        for key in jerk_keys {
            t.line(key, true, variant_index, "");
            t.field(
                key,
                have_default_jerk,
                variant_index,
                "Set default jerk above zero to edit jerk for individual extrusion roles.",
            );
        }
    }
}

use super::Toggle;

pub(super) fn run(t: &mut Toggle<'_>) {
    let is_belt_printer = t.is_belt_printer();
    let is_belt_tilted = t.is_belt_tilted();
    let have_skirt = t.int("skirt_loops") > 0 && !is_belt_printer;
    let skirt_reason = "Use a non-belt printer with skirt loops above zero to use this setting.";
    t.field(
        "skirt_height",
        have_skirt && !t.enum_is("draft_shield", "enabled"),
        -1,
        "Use a non-belt printer with skirt loops above zero and disable the full-height draft shield to edit skirt height.",
    );
    t.line("single_loop_draft_shield", have_skirt, -1, skirt_reason);
    for key in [
        "skirt_type",
        "min_skirt_length",
        "skirt_distance",
        "skirt_start_angle",
        "skirt_speed",
        "draft_shield",
    ] {
        t.field(key, have_skirt, -1, skirt_reason);
    }
    if is_belt_printer {
        let belt_skirt_reason = "Skirts are unavailable for belt printers.";
        t.field("skirt_loops", false, -1, belt_skirt_reason);
        t.field("skirt_height", false, -1, belt_skirt_reason);
    }

    let have_brim = !t.enum_is("brim_type", "no_brim");
    let brim_reason = "Select a brim type other than No brim to use this setting.";
    t.field("brim_object_gap", have_brim, -1, brim_reason);
    let flat_bed_brim_reason =
        "Enable a brim on a printer without a tilted belt to use this setting.";
    t.field(
        "brim_use_efc_outline",
        have_brim && !is_belt_tilted,
        -1,
        flat_bed_brim_reason,
    );
    t.field(
        "combine_brims",
        have_brim && !is_belt_tilted,
        -1,
        flat_bed_brim_reason,
    );
    let have_brim_width =
        have_brim && !t.enum_is("brim_type", "auto_brim") && !t.enum_is("brim_type", "painted");
    t.field(
        "brim_width",
        have_brim_width || (have_brim && is_belt_tilted),
        -1,
        "Select a brim type with an editable width, or enable a brim on a tilted belt printer.",
    );
    t.field("brim_flow_ratio", have_brim, -1, brim_reason);
    for key in ["leading_brim_length", "extra_brim_width"] {
        t.line(
            key,
            is_belt_tilted,
            -1,
            "This setting requires a belt printer with a tilted slicing plane.",
        );
        t.field(
            key,
            is_belt_tilted && have_brim,
            -1,
            "Enable a brim on a belt printer with a tilted slicing plane to use this setting.",
        );
    }
    let wall_filament_reason = "Enable walls or a brim to select the wall filament.";
    t.field(
        "outer_wall_filament_id",
        t.have_perimeters() || have_brim,
        -1,
        wall_filament_reason,
    );
    t.field(
        "inner_wall_filament_id",
        t.have_perimeters() || have_brim,
        -1,
        wall_filament_reason,
    );

    let have_auto_brim_ear = t.enum_is("brim_type", "brim_ears") && !is_belt_tilted;
    let have_painted_brim_ear = t.enum_is("brim_type", "painted") && !is_belt_tilted;
    t.label(
        "brim_width",
        if have_auto_brim_ear {
            "Brim ear radius"
        } else {
            "Brim width"
        },
        -1,
    );
    let brim_width = t.float("brim_width");
    let brim_width_reason = "Set brim width above zero to edit brim ear detection.";
    t.field(
        "brim_ears_max_angle",
        brim_width > 0.0,
        -1,
        brim_width_reason,
    );
    t.field(
        "brim_ears_detection_length",
        brim_width > 0.0,
        -1,
        brim_width_reason,
    );
    t.field(
        "brim_ears_outer_only",
        have_painted_brim_ear || brim_width > 0.0,
        -1,
        "Use painted brim ears or set brim width above zero to edit this setting.",
    );
    let automatic_brim_ear_reason =
        "Select automatic brim ears on a printer without a tilted belt to use this setting.";
    t.line(
        "brim_ears_max_angle",
        have_auto_brim_ear,
        -1,
        automatic_brim_ear_reason,
    );
    t.line(
        "brim_ears_detection_length",
        have_auto_brim_ear,
        -1,
        automatic_brim_ear_reason,
    );
    t.line(
        "brim_ears_outer_only",
        have_auto_brim_ear || have_painted_brim_ear,
        -1,
        "Select automatic or painted brim ears on a printer without a tilted belt to use this setting.",
    );

    t.line(
        "elefant_foot_compensation_layers",
        t.float("elefant_foot_compensation") > 0.0
            || t.float("elefant_foot_layers_density") < 100.0,
        -1,
        "Enable elephant foot compensation or set elephant foot layer density below 100% to use this setting.",
    );
}

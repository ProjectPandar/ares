use super::{ConfigRuleChange, Toggle};

pub(super) fn run(t: &mut Toggle<'_>) {
    let has_fuzzy_skin = !t.enum_is("fuzzy_skin", "disabled_fuzzy");
    for key in [
        "fuzzy_skin_mode",
        "fuzzy_skin_noise_type",
        "fuzzy_skin_point_distance",
        "fuzzy_skin_thickness",
        "fuzzy_skin_first_layer",
    ] {
        t.line(
            key,
            has_fuzzy_skin,
            -1,
            "Enable fuzzy skin to use this setting.",
        );
    }
    let is_ripple = t.enum_is("fuzzy_skin_noise_type", "ripple");
    let ripple_noise_reason = "Enable fuzzy skin with Ripple noise to use this setting.";
    t.line(
        "fuzzy_skin_scale",
        !t.enum_is("fuzzy_skin_noise_type", "classic") && has_fuzzy_skin && !is_ripple,
        -1,
        "Enable fuzzy skin and select a noise type other than Classic or Ripple to edit noise scale.",
    );
    t.line(
        "fuzzy_skin_octaves",
        !t.enum_is("fuzzy_skin_noise_type", "classic")
            && !t.enum_is("fuzzy_skin_noise_type", "voronoi")
            && has_fuzzy_skin
            && !is_ripple,
        -1,
        "Enable fuzzy skin and select a noise type other than Classic, Voronoi or Ripple to edit noise octaves.",
    );
    t.line(
        "fuzzy_skin_persistence",
        (t.enum_is("fuzzy_skin_noise_type", "perlin")
            || t.enum_is("fuzzy_skin_noise_type", "billow"))
            && has_fuzzy_skin
            && !is_ripple,
        -1,
        "Enable fuzzy skin with Perlin or Billow noise to edit persistence.",
    );
    for key in [
        "fuzzy_skin_ripples_per_layer",
        "fuzzy_skin_ripple_offset",
        "fuzzy_skin_layers_between_ripple_offset",
    ] {
        t.line(key, is_ripple && has_fuzzy_skin, -1, ripple_noise_reason);
    }

    let have_arachne = t.enum_is("wall_generator", "arachne");
    for key in [
        "wall_transition_length",
        "wall_transition_filter_deviation",
        "wall_transition_angle",
        "min_feature_size",
        "min_length_factor",
        "min_bead_width",
        "wall_distribution_count",
        "initial_layer_min_bead_width",
        "wall_maximum_resolution",
        "wall_maximum_deviation",
    ] {
        t.line(
            key,
            have_arachne,
            -1,
            "Select the Arachne wall generator to use this setting.",
        );
    }
    t.field(
        "detect_thin_wall",
        !have_arachne,
        -1,
        "Thin wall detection is unavailable with the Arachne wall generator.",
    );

    let is_role_based_wipe_speed = t.boolean("role_based_wipe_speed");
    t.field(
        "wipe_speed",
        !is_role_based_wipe_speed,
        -1,
        "Disable role-based wipe speed to edit wipe speed manually.",
    );
    let have_wipe_inward = t.boolean("wipe_inward");
    t.line(
        "wipe_inward_distance",
        have_wipe_inward,
        -1,
        "Enable inward wiping to edit inward wipe distance.",
    );

    for key in ["accel_to_decel_enable", "accel_to_decel_factor"] {
        t.line(
            key,
            t.is_klipper(),
            -1,
            "This setting requires the Klipper G-code flavor.",
        );
    }
    if t.is_klipper() {
        t.field(
            "accel_to_decel_factor",
            t.boolean("accel_to_decel_enable"),
            -1,
            "Enable acceleration to deceleration to edit its factor.",
        );
    }
    t.line(
        "exclude_object_tolerance",
        t.is_klipper() && t.boolean("exclude_object"),
        -1,
        "Enable excluding objects with the Klipper G-code flavor to edit the outline tolerance.",
    );

    let have_make_overhang_printable = t.boolean("make_overhang_printable");
    let printable_overhang_reason = "Enable making overhangs printable to use this setting.";
    t.line(
        "make_overhang_printable_angle",
        have_make_overhang_printable,
        -1,
        printable_overhang_reason,
    );
    t.line(
        "make_overhang_printable_hole_size",
        have_make_overhang_printable,
        -1,
        printable_overhang_reason,
    );

    let has_top_shell_layers =
        t.int("top_shell_layers") > 0 || (t.has_spiral_vase() && t.int("bottom_shell_layers") > 1);
    let top_shell_layers_reason = "This setting requires top shell layers, or more than one bottom shell layer in spiral vase mode.";
    let has_bottom_shell = t.int("bottom_shell_layers") > 0;
    let bottom_shell_reason = "Set bottom shell layers above zero to use this setting.";
    t.line(
        "only_one_wall_first_layer",
        has_bottom_shell,
        -1,
        bottom_shell_reason,
    );
    t.line(
        "only_one_wall_top",
        has_top_shell_layers,
        -1,
        top_shell_layers_reason,
    );
    t.line(
        "min_width_top_surface",
        (has_top_shell_layers && t.boolean("only_one_wall_top"))
            || (t.float("min_length_factor") > 0.5 && have_arachne),
        -1,
        "Enable only one wall on top surfaces with top shell layers, or use Arachne with a minimum wall length factor above 0.5.",
    );

    for key in [
        "hole_to_polyhole_threshold",
        "hole_to_polyhole_twisted",
        "hole_to_polyhole_max_edges",
    ] {
        t.line(
            key,
            t.boolean("hole_to_polyhole"),
            -1,
            "Enable converting holes to polyholes to use this setting.",
        );
    }

    let has_detect_overhang_wall = t.boolean("detect_overhang_wall");
    let has_overhang_reverse = t.boolean("overhang_reverse");
    let allow_overhang_reverse = !t.has_spiral_vase();
    t.line(
        "unsupported_wall_last",
        has_detect_overhang_wall,
        -1,
        "Enable overhang wall detection to use this setting.",
    );
    t.line(
        "overhang_reverse",
        allow_overhang_reverse,
        -1,
        "Reverse overhang direction is unavailable in spiral vase mode.",
    );
    t.line(
        "overhang_reverse_internal_only",
        allow_overhang_reverse && has_overhang_reverse,
        -1,
        "Disable spiral vase mode and enable reverse overhang direction to use this setting.",
    );
    let has_overhang_reverse_internal_only = t.boolean("overhang_reverse_internal_only");
    if has_overhang_reverse_internal_only {
        let token = t.token("overhang_reverse_threshold").trim().to_owned();
        if t.float("overhang_reverse_threshold") != 0.0 || !token.ends_with('%') {
            t.changes.push(ConfigRuleChange {
                key: "overhang_reverse_threshold",
                value: "0%".to_owned(),
            });
            t.config
                .set_deserialize_strict("overhang_reverse_threshold", "0%")
                .expect("overhang_reverse_threshold is a registered option");
        }
    }
    t.line(
        "overhang_reverse_threshold",
        has_detect_overhang_wall
            && allow_overhang_reverse
            && has_overhang_reverse
            && !has_overhang_reverse_internal_only,
        -1,
        "Enable overhang wall detection and reverse overhang direction, disable spiral vase mode, and turn off reversing internal perimeters only.",
    );
    t.line(
        "timelapse_type",
        t.facts.is_bbl_printer,
        -1,
        "This setting requires a Bambu Lab printer.",
    );

    let have_small_area_infill_flow_compensation = t.boolean("small_area_infill_flow_compensation");
    t.line(
        "small_area_infill_flow_compensation_model",
        have_small_area_infill_flow_compensation,
        -1,
        "Enable small area infill flow compensation to edit its model.",
    );

    let is_belt_printer = t.is_belt_printer();
    t.field(
        "seam_slope_type",
        !t.has_spiral_vase() && !is_belt_printer,
        -1,
        "Scarf seams are unavailable in spiral vase mode and for belt printers.",
    );
    let has_seam_slope =
        !t.has_spiral_vase() && !is_belt_printer && !t.enum_is("seam_slope_type", "none");
    let scarf_seam_reason = "Enable scarf seams on a non-belt printer with spiral vase mode disabled to use this setting.";
    for key in [
        "seam_slope_conditional",
        "seam_slope_start_height",
        "seam_slope_entire_loop",
        "seam_slope_min_length",
        "seam_slope_steps",
        "seam_slope_inner_walls",
        "scarf_joint_speed",
        "scarf_joint_flow_ratio",
    ] {
        t.line(key, has_seam_slope, -1, scarf_seam_reason);
    }
    t.field(
        "seam_slope_min_length",
        !t.boolean("seam_slope_entire_loop"),
        -1,
        "Disable scarfing the entire loop to edit the minimum scarf length.",
    );
    let conditional_scarf_reason = "Enable conditional scarf seams on a non-belt printer with spiral vase mode disabled to use this setting.";
    for key in ["scarf_angle_threshold", "scarf_overhang_threshold"] {
        t.line(
            key,
            has_seam_slope && t.boolean("seam_slope_conditional"),
            -1,
            conditional_scarf_reason,
        );
    }

    let use_beam_interlocking = t.boolean("interlocking_beam");
    let beam_interlocking_reason = "Enable beam interlocking to use this setting.";
    t.line(
        "mmu_segmented_region_interlocking_depth",
        !use_beam_interlocking,
        -1,
        "Disable beam interlocking to edit segmented region interlocking depth.",
    );
    for key in [
        "interlocking_beam_width",
        "interlocking_orientation",
        "interlocking_beam_layer_count",
        "interlocking_depth",
        "interlocking_boundary_avoidance",
    ] {
        t.line(key, use_beam_interlocking, -1, beam_interlocking_reason);
    }

    let lattice_options = t.enum_is("sparse_infill_pattern", "lateral-lattice");
    for key in ["lateral_lattice_angle_1", "lateral_lattice_angle_2"] {
        t.line(
            key,
            lattice_options,
            -1,
            "Select the Lateral Lattice sparse infill pattern to use this setting.",
        );
    }
    let lightning_options = t.enum_is("sparse_infill_pattern", "lightning") && t.have_infill();
    for key in [
        "lightning_overhang_angle",
        "lightning_prune_angle",
        "lightning_straightening_angle",
    ] {
        t.line(
            key,
            lightning_options,
            -1,
            "Select the Lightning sparse infill pattern to use this setting.",
        );
    }
    let fill_adaptive = t.enum_is("sparse_infill_pattern", "adaptivecubic")
        || t.enum_is("sparse_infill_pattern", "supportcubic");
    t.field(
        "sparse_infill_rotate_template",
        !fill_adaptive,
        -1,
        "Infill rotation templates are unavailable for Adaptive Cubic and Support Cubic infill.",
    );
    t.field(
        "infill_direction",
        t.text("sparse_infill_rotate_template").is_empty() && !fill_adaptive,
        -1,
        "Clear the sparse infill rotation template and choose a pattern other than Adaptive Cubic or Support Cubic to edit infill direction.",
    );
    t.field(
        "solid_infill_direction",
        t.text("solid_infill_rotate_template").is_empty(),
        -1,
        "Clear the solid infill rotation template to edit solid infill direction.",
    );
    t.line(
        "infill_overhang_angle",
        t.enum_is("sparse_infill_pattern", "lateral-honeycomb"),
        -1,
        "Select the Lateral Honeycomb sparse infill pattern to use this setting.",
    );
    t.line(
        "enable_wrapping_detection",
        t.facts.printer.support_wrapping_detection,
        -1,
        "The selected printer does not support wrapping detection.",
    );
}

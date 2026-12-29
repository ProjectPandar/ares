use super::Toggle;

fn is_tree(t: &Toggle<'_>) -> bool {
    t.enum_is("support_type", "tree(auto)") || t.enum_is("support_type", "tree(manual)")
}

fn is_auto(t: &Toggle<'_>) -> bool {
    t.enum_is("support_type", "normal(auto)") || t.enum_is("support_type", "tree(auto)")
}

pub(super) fn run(t: &mut Toggle<'_>) {
    let is_belt_printer = t.is_belt_printer();
    let have_raft = t.int("raft_layers") > 0 && !is_belt_printer;
    if is_belt_printer {
        t.field(
            "raft_layers",
            false,
            -1,
            "Rafts are unavailable for belt printers.",
        );
    }
    let have_support_material = t.boolean("enable_support") || have_raft;
    let enable_support_reason = "Enable support to edit this setting.";
    let support_reason = if is_belt_printer {
        enable_support_reason
    } else {
        "Enable support or add raft layers to edit this setting."
    };

    let have_support_interface =
        t.int("support_interface_top_layers") > 0 || t.int("support_interface_bottom_layers") > 0;
    let have_support_soluble = have_support_material && t.float("support_top_z_distance") == 0.0;
    for key in [
        "support_style",
        "support_base_pattern",
        "support_base_pattern_spacing",
        "support_expansion",
        "support_angle",
        "support_interface_pattern",
        "support_interface_top_layers",
        "support_interface_bottom_layers",
        "bridge_no_support",
        "max_bridge_length",
        "support_top_z_distance",
        "support_bottom_z_distance",
        "support_type",
        "support_on_build_plate_only",
        "support_critical_regions_only",
        "support_interface_not_for_body",
        "support_object_xy_distance",
        "support_object_first_layer_gap",
        "independent_support_layer_height",
    ] {
        t.field(key, have_support_material, -1, support_reason);
    }
    t.field(
        "support_threshold_angle",
        have_support_material && is_auto(t),
        -1,
        if !have_support_material {
            support_reason
        } else {
            "Select an automatic support type to edit the threshold angle."
        },
    );
    t.field(
        "support_threshold_overlap",
        t.int("support_threshold_angle") == 0 && have_support_material && is_auto(t),
        -1,
        if !have_support_material {
            support_reason
        } else {
            "Select an automatic support type and set the threshold angle to zero to edit threshold overlap."
        },
    );

    let support_is_tree = t.boolean("enable_support") && is_tree(t);
    let support_style = [
        "organic",
        "default",
        "tree_slim",
        "tree_strong",
        "tree_hybrid",
    ]
    .into_iter()
    .find(|style| t.enum_is("support_style", style))
    .unwrap_or("");
    let support_is_organic =
        support_is_tree && (support_style == "organic" || support_style == "default");
    let support_is_normal_tree = support_is_tree && !support_is_organic;

    t.line(
        "support_threshold_overlap",
        !support_is_tree,
        -1,
        "Threshold overlap is unavailable for tree supports.",
    );
    for key in [
        "tree_support_branch_angle",
        "tree_support_branch_distance",
        "tree_support_branch_diameter",
        "tree_support_auto_brim",
        "tree_support_brim_width",
    ] {
        t.line(
            key,
            support_is_normal_tree,
            -1,
            "Enable tree supports and select a style other than Organic or Default to show this setting.",
        );
    }
    for key in [
        "tree_support_branch_angle_organic",
        "tree_support_branch_distance_organic",
        "tree_support_branch_diameter_organic",
        "tree_support_angle_slow",
        "tree_support_tip_diameter",
        "tree_support_top_rate",
        "tree_support_branch_diameter_angle",
    ] {
        t.line(
            key,
            support_is_organic,
            -1,
            "Enable tree supports with the Organic or Default style to show this setting.",
        );
    }
    t.line(
        "independent_support_layer_height",
        have_support_material && !support_is_organic,
        -1,
        if !have_support_material {
            support_reason
        } else {
            "Independent support layer height is unavailable for organic tree supports."
        },
    );
    t.field(
        "tree_support_brim_width",
        support_is_tree && !t.boolean("tree_support_auto_brim"),
        -1,
        "Enable tree supports and turn off automatic brim width to edit the tree support brim width.",
    );
    t.line(
        "max_bridge_length",
        support_is_tree,
        -1,
        "Enable tree supports to show the maximum bridge length.",
    );
    t.line(
        "bridge_no_support",
        !support_is_tree,
        -1,
        "Tree supports use maximum bridge length instead of the bridge support setting.",
    );
    t.line(
        "support_critical_regions_only",
        is_auto(t) && support_is_tree,
        -1,
        "Enable automatic tree supports to show this setting.",
    );

    for key in [
        "support_interface_filament",
        "support_interface_loop_pattern",
        "support_bottom_interface_spacing",
    ] {
        t.field(
            key,
            have_support_material && have_support_interface,
            -1,
            if !have_support_material {
                support_reason
            } else {
                "Set top or bottom support interface layers above zero to edit this setting."
            },
        );
    }
    let can_ironing_support =
        have_raft || (have_support_material && t.int("support_interface_top_layers") > 0);
    t.field(
        "support_ironing",
        can_ironing_support,
        -1,
        "Enable a raft, or enable supports with top interface layers, to use support ironing.",
    );
    let has_support_ironing = can_ironing_support && t.boolean("support_ironing");
    for key in [
        "support_ironing_pattern",
        "support_ironing_flow",
        "support_ironing_spacing",
    ] {
        t.line(
            key,
            has_support_ironing,
            -1,
            "Enable support ironing with a raft or top support interface layers to show this setting.",
        );
    }
    let spacing_reason = if !have_support_material {
        support_reason
    } else if !have_support_interface {
        "Set top or bottom support interface layers above zero to edit interface spacing."
    } else {
        "Support ironing requires a solid interface, so interface spacing cannot be edited."
    };
    t.field(
        "support_interface_spacing",
        have_support_material && have_support_interface && !has_support_ironing,
        -1,
        spacing_reason,
    );
    for key in [
        "small_support_perimeter_speed",
        "small_support_perimeter_threshold",
    ] {
        t.field(key, t.boolean("enable_support"), -1, enable_support_reason);
    }

    let have_skirt = t.int("skirt_loops") > 0 && !is_belt_printer;
    let have_brim = !t.enum_is("brim_type", "no_brim");
    t.field(
        "inner_wall_line_width",
        t.have_perimeters() || have_skirt || have_brim,
        -1,
        "Enable walls, a skirt or a brim to edit inner wall line width.",
    );
    t.field(
        "support_filament",
        have_support_material || have_skirt,
        -1,
        "Enable support, a raft, or a skirt to select the support filament.",
    );

    t.line(
        "raft_contact_distance",
        have_raft && !have_support_soluble,
        -1,
        if !have_raft {
            "Add raft layers to show raft contact distance."
        } else {
            "Raft contact distance is unavailable when the top support Z distance is zero."
        },
    );
    t.line(
        "raft_expansion",
        have_raft,
        -1,
        "Add raft layers to show raft expansion.",
    );
    t.field(
        "raft_expansion",
        !(is_tree(t)
            && matches!(
                support_style,
                "tree_slim" | "tree_strong" | "tree_hybrid"
            )),
        -1,
        "Slim, Strong and Hybrid tree supports use first layer expansion instead of raft expansion.",
    );
    t.field(
        "raft_first_layer_density",
        have_support_material,
        -1,
        support_reason,
    );
    t.field(
        "raft_first_layer_expansion",
        have_support_material
            && ((!support_is_normal_tree || support_style == "tree_hybrid") || have_raft),
        -1,
        if !have_support_material {
            support_reason
        } else {
            "Add a raft or choose a tree support style other than Slim or Strong to edit first layer expansion."
        },
    );
}

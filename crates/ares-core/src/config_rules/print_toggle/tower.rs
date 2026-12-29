use super::Toggle;
use crate::WipeTowerType;

pub(super) fn run(t: &mut Toggle<'_>) {
    let variant_index = t.variant_index();
    let has_ironing = !t.enum_is("ironing_type", "no ironing");
    for key in [
        "ironing_pattern",
        "ironing_flow",
        "ironing_spacing",
        "ironing_angle",
        "ironing_inset",
        "ironing_angle_fixed",
    ] {
        t.line(key, has_ironing, -1, "Enable ironing to use this setting.");
    }
    let has_rectilinear_ironing = t.enum_is("ironing_pattern", "rectilinear");
    for key in ["ironing_angle", "ironing_angle_fixed"] {
        t.field(
            key,
            has_ironing && has_rectilinear_ironing,
            -1,
            "Enable ironing with the Rectilinear pattern to edit ironing angles.",
        );
    }
    let is_belt_printer = t.is_belt_printer();
    let have_raft = t.int("raft_layers") > 0 && !is_belt_printer;
    let have_support_material = t.boolean("enable_support") || have_raft;
    let can_ironing_support =
        have_raft || (have_support_material && t.int("support_interface_top_layers") > 0);
    let has_support_ironing = can_ironing_support && t.boolean("support_ironing");
    t.line(
        "ironing_speed",
        has_ironing || has_support_ironing,
        -1,
        "Enable ironing or support ironing to edit ironing speed.",
    );

    let has_zaa = t.boolean("zaa_enabled");
    for key in [
        "zaa_minimize_perimeter_height",
        "zaa_min_z",
        "zaa_dont_alternate_fill_direction",
        "ironing_expansion",
    ] {
        t.line(key, has_zaa, -1, "Enable Z contouring to use this setting.");
    }

    let have_sequential_printing = t.enum_is("print_sequence", "by object");
    t.field(
        "print_order",
        !have_sequential_printing,
        -1,
        "Print order cannot be edited when the print sequence is By object.",
    );
    t.field(
        "single_extruder_multi_material",
        !t.facts.is_bbl_printer,
        -1,
        "This setting is unavailable for Bambu Lab printers.",
    );

    let bsemm = t.facts.printer.single_extruder_multi_material;
    let supports_wipe_tower_2 =
        !t.facts.is_bbl_printer && t.facts.printer.wipe_tower_type == WipeTowerType::Type2;
    t.field(
        "ooze_prevention",
        !bsemm,
        -1,
        "This setting is unavailable in single extruder multimaterial mode.",
    );
    let have_ooze_prevention = t.boolean("ooze_prevention");
    let ooze_prevention_reason = "Enable ooze prevention to use this setting.";
    t.line(
        "standby_temperature_delta",
        have_ooze_prevention,
        -1,
        ooze_prevention_reason,
    );
    t.line(
        "preheat_time",
        have_ooze_prevention,
        -1,
        ooze_prevention_reason,
    );
    let preheat_steps = t.int("preheat_steps");
    t.line(
        "preheat_steps",
        have_ooze_prevention && preheat_steps > 0,
        -1,
        "Enable ooze prevention and use a positive number of preheat steps to show this setting.",
    );

    let have_prime_tower = t.boolean("enable_prime_tower");
    let have_belt_purge_tower = is_belt_printer && t.facts.printer.enable_belt_purge_tower;
    t.line(
        "belt_purge_tower_width",
        have_belt_purge_tower,
        -1,
        "Enable the belt purge tower in the belt printer settings to use this setting.",
    );
    let prime_tower_reason = "Enable the prime tower on a non-belt printer to use this setting.";
    for key in [
        "prime_tower_width",
        "prime_tower_brim_width",
        "prime_tower_skip_points",
        "wipe_tower_wall_type",
        "prime_tower_infill_gap",
        "prime_tower_enable_framework",
        "enable_tower_interface_features",
    ] {
        t.line(
            key,
            have_prime_tower && !is_belt_printer,
            -1,
            prime_tower_reason,
        );
    }
    t.line(
        "enable_tower_interface_cooldown_during_tower",
        have_prime_tower
            && !is_belt_printer
            && t.boolean("enable_tower_interface_features"),
        -1,
        "Enable the prime tower and tower interface features on a non-belt printer to use this setting.",
    );
    let purge_in_primetower = t.facts.printer.purge_in_prime_tower;
    for key in [
        "wipe_tower_rotation_angle",
        "wipe_tower_cone_angle",
        "wipe_tower_extra_spacing",
        "wipe_tower_max_purge_speed",
        "wipe_tower_bridging",
        "wipe_tower_extra_flow",
    ] {
        t.line(
            key,
            have_prime_tower && supports_wipe_tower_2 && !is_belt_printer,
            -1,
            "Enable the prime tower and select wipe tower Type 2 on a non-Bambu, non-belt printer.",
        );
    }
    t.line(
        "wipe_tower_no_sparse_layers",
        have_prime_tower && !is_belt_printer,
        -1,
        prime_tower_reason,
    );
    t.line(
        "wipe_tower_sparse_layers_combination",
        have_prime_tower && !is_belt_printer && !t.boolean("wipe_tower_no_sparse_layers"),
        -1,
        "Enable the prime tower on a non-belt printer and turn off skipping sparse tower layers to use layer combination.",
    );
    let have_rib_wall =
        t.enum_is("wipe_tower_wall_type", "rib") && have_prime_tower && !is_belt_printer;
    let rib_wall_reason =
        "Enable the prime tower with Rib walls on a non-belt printer to use this setting.";
    t.line(
        "wipe_tower_cone_angle",
        have_prime_tower
            && supports_wipe_tower_2
            && !is_belt_printer
            && t.enum_is("wipe_tower_wall_type", "cone"),
        -1,
        "Enable a Type 2 prime tower with Cone walls on a non-Bambu, non-belt printer.",
    );
    for key in [
        "wipe_tower_extra_rib_length",
        "wipe_tower_rib_width",
        "wipe_tower_fillet_wall",
    ] {
        t.line(key, have_rib_wall, -1, rib_wall_reason);
    }
    t.field(
        "prime_tower_width",
        have_prime_tower && !have_rib_wall && !is_belt_printer,
        -1,
        "Enable the prime tower on a non-belt printer and choose a wall type other than Rib to edit tower width.",
    );
    t.line(
        "single_extruder_multi_material_priming",
        !bsemm && have_prime_tower && supports_wipe_tower_2 && !is_belt_printer,
        -1,
        "Enable a Type 2 prime tower on a non-Bambu, non-belt printer and disable single extruder multimaterial mode.",
    );

    let use_cyclic_ordering = t.enum_is("toolchange_ordering", "cyclic");
    let cyclic_order_reason = "Select Cyclic tool change ordering to use this setting.";
    t.line(
        "toolchange_cyclic_order",
        use_cyclic_ordering,
        -1,
        cyclic_order_reason,
    );
    t.line(
        "toolchange_cyclic_first_layer",
        use_cyclic_ordering,
        -1,
        cyclic_order_reason,
    );
    t.line(
        "prime_volume",
        have_prime_tower && (!purge_in_primetower || !bsemm),
        -1,
        "Enable the prime tower and either disable purging in the prime tower or disable single extruder multimaterial mode.",
    );
    t.field(
        "prime_volume",
        supports_wipe_tower_2,
        -1,
        "The Type 1 prime tower takes the prime volume from each filament, on its Multimaterial page.",
    );
    for key in [
        "flush_into_infill",
        "flush_into_support",
        "flush_into_objects",
    ] {
        t.field(
            key,
            have_prime_tower,
            -1,
            "Enable the prime tower to use this setting.",
        );
    }
    let have_avoid_crossing_perimeters = t.boolean("reduce_crossing_wall");
    t.line(
        "max_travel_detour_distance",
        have_avoid_crossing_perimeters,
        -1,
        "Enable avoiding crossing walls to edit the maximum travel detour distance.",
    );
    let has_set_other_flow_ratios = t.boolean("set_other_flow_ratios");
    for key in [
        "first_layer_flow_ratio",
        "outer_wall_flow_ratio",
        "inner_wall_flow_ratio",
        "overhang_flow_ratio",
        "sparse_infill_flow_ratio",
        "internal_solid_infill_flow_ratio",
        "gap_fill_flow_ratio",
        "support_flow_ratio",
        "support_interface_flow_ratio",
    ] {
        t.line(
            key,
            has_set_other_flow_ratios,
            -1,
            "Enable setting other flow ratios to use this setting.",
        );
    }
    let has_overhang_speed = t.bool_at("enable_overhang_speed", variant_index);
    let overhang_speed_reason = "Enable slowing down for overhangs to use this setting.";
    for key in [
        "overhang_1_4_speed",
        "overhang_2_4_speed",
        "overhang_3_4_speed",
        "overhang_4_4_speed",
    ] {
        t.line(
            key,
            has_overhang_speed,
            variant_index,
            overhang_speed_reason,
        );
    }
    t.line(
        "slowdown_for_curled_perimeters",
        has_overhang_speed,
        variant_index,
        overhang_speed_reason,
    );
    t.line(
        "flush_into_objects",
        !t.facts.is_global_config(),
        -1,
        "This setting is available in object settings rather than global print settings.",
    );
    t.line(
        "support_interface_not_for_body",
        t.int("support_interface_filament") != 0 && t.int("support_filament") == 0,
        -1,
        "Select a specific support interface filament and use the default support filament to show this setting.",
    );
}
